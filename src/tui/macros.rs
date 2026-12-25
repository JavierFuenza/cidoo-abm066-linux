//! "Macros" tab: edit the keyboard's VIA macros as text.

use std::path::{Path, PathBuf};
use std::thread;

use anyhow::{Context, Result};
use chrono::Local;
use serde_json::{json, Value};

use super::app::{App, Msg};
use crate::macros;
use crate::via::{MacroBuffer, Via};

#[derive(Default)]
pub struct MacrosState {
    pub count: usize,
    pub size: usize,
    /// Text of each macro as stored on the keyboard.
    pub saved: Vec<String>,
    /// Text being edited; differs from `saved` until "Guardar".
    pub drafts: Vec<String>,
    pub selected: usize,
    pub editing: bool,
    /// Cursor position in characters.
    pub cursor: usize,
    pub loading: bool,
    pub error: Option<String>,
    backed_up: bool,
    /// Already warned that quitting loses the unsaved drafts.
    pub quit_warned: bool,
    /// The keyboard's buffer still has the "write in progress" mark.
    pub interrupted: bool,
}

impl MacrosState {
    pub fn loaded(&self) -> bool {
        !self.saved.is_empty()
    }

    pub fn dirty(&self, i: usize) -> bool {
        self.drafts.get(i) != self.saved.get(i)
    }

    pub fn any_dirty(&self) -> bool {
        (0..self.count).any(|i| self.dirty(i))
    }

    pub fn current(&self) -> &str {
        self.drafts.get(self.selected).map(String::as_str).unwrap_or("")
    }

    /// The buffer to write, or the first macro that does not parse.
    pub fn encode(&self) -> Result<Vec<u8>, (usize, String)> {
        let parts = self
            .drafts
            .iter()
            .enumerate()
            .map(|(i, t)| macros::from_text(t).map_err(|e| (i, e)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(macros::join_buffer(&parts))
    }

    fn set_buffer(&mut self, b: &MacroBuffer) {
        self.count = b.count as usize;
        self.size = b.size as usize;
        self.saved = macros::split_buffer(&b.bytes, self.count).iter().map(|m| macros::to_text(m)).collect();
        self.drafts = self.saved.clone();
        self.selected = self.selected.min(self.count.saturating_sub(1));
        self.cursor = self.current().chars().count();
    }

    // ------------------------------------------------------------ editor

    fn draft_mut(&mut self) -> Option<&mut String> {
        self.drafts.get_mut(self.selected)
    }

    fn byte_at(&self, char_pos: usize) -> usize {
        let s = self.current();
        s.char_indices().nth(char_pos).map(|(i, _)| i).unwrap_or(s.len())
    }

    pub fn insert(&mut self, text: &str) {
        let at = self.byte_at(self.cursor);
        if let Some(d) = self.draft_mut() {
            d.insert_str(at, text);
            self.cursor += text.chars().count();
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.cursor -= 1;
        let at = self.byte_at(self.cursor);
        if let Some(d) = self.draft_mut()
            && at < d.len()
        {
            d.remove(at);
        }
    }

    pub fn delete(&mut self) {
        let at = self.byte_at(self.cursor);
        if let Some(d) = self.draft_mut()
            && at < d.len()
        {
            d.remove(at);
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let n = self.current().chars().count() as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, n) as usize;
    }

    pub fn cursor_home(&mut self) {
        self.cursor = 0;
    }

    pub fn cursor_end(&mut self) {
        self.cursor = self.current().chars().count();
    }

    pub fn select(&mut self, i: usize) {
        if i < self.count {
            self.selected = i;
            self.cursor_end();
        }
    }
}

/// What a macro does, step by step, for the panel under the editor.
pub fn steps(text: &str) -> Result<Vec<String>, String> {
    let bytes = macros::from_text(text)?;
    let name = |kc: u8| crate::keycodes::describe(kc as u16, &[]).1;
    let mut out: Vec<String> = vec![];
    let mut typed = String::new();
    let flush = |typed: &mut String, out: &mut Vec<String>| {
        if !typed.is_empty() {
            out.push(format!("Escribe «{}»", std::mem::take(typed)));
        }
    };
    let mut i = 0;
    while i < bytes.len() {
        // ñ / Ñ come back as text from to_text; show them as typed text
        let piece = macros::to_text(&bytes[i..]);
        if piece.starts_with('ñ') || piece.starts_with('Ñ') {
            typed.push(piece.chars().next().unwrap_or('ñ'));
            i += if piece.starts_with('Ñ') { 6 } else { 2 };
            continue;
        }
        if let Some((keys, len)) = macros::combo_at(&bytes[i..]) {
            flush(&mut typed, &mut out);
            let names: Vec<String> = keys.iter().map(|&k| name(k)).collect();
            out.push(format!("Pulsa {}", names.join(" + ")));
            i += len;
            continue;
        }
        match bytes[i] {
            p @ 1..=3 if i + 1 < bytes.len() => {
                flush(&mut typed, &mut out);
                let verb = ["Toca", "Mantiene", "Suelta"][p as usize - 1];
                out.push(format!("{verb} {}", name(bytes[i + 1])));
                i += 2;
            }
            b @ 0x20..=0x7e => {
                typed.push(b as char);
                i += 1;
            }
            b => {
                flush(&mut typed, &mut out);
                out.push(format!("Byte 0x{b:02X}"));
                i += 1;
            }
        }
    }
    flush(&mut typed, &mut out);
    Ok(out)
}

/// `raw`, when given, is the keyboard's whole buffer as read, kept for
/// reference next to the editable texts.
fn backup_json(texts: &[String], raw: Option<&[u8]>) -> Value {
    let mut v = json!({ "keyboard": "CIDOO ABM066", "macros": texts });
    if let Some(raw) = raw {
        v["raw_buffer_hex"] = Value::String(crate::protocol::hex(raw));
    }
    v
}

fn save_backup(texts: &[String], raw: Option<&[u8]>, prefix: &str) -> Result<PathBuf> {
    let dir = crate::data_dir().context("no encuentro ~/.local/share")?;
    let path = dir.join(format!("{prefix}-{}.json", Local::now().format("%Y%m%d-%H%M%S")));
    std::fs::write(&path, serde_json::to_string_pretty(&backup_json(texts, raw))?)?;
    Ok(path)
}

fn texts_from_json(text: &str) -> Result<Vec<String>> {
    let v: Value = serde_json::from_str(text).context("no es un archivo JSON válido")?;
    serde_json::from_value(v["macros"].clone()).context("no tiene una lista «macros» de textos")
}

impl App {
    pub fn macros_read(&mut self) {
        if self.macros.loading {
            return;
        }
        self.macros.loading = true;
        self.macros.editing = false;
        let tx = self.tx.clone();
        let debug = self.debug;
        thread::spawn(move || {
            #[cfg(debug_assertions)]
            if std::env::var_os("CIDOO_DEMO_KEYMAP").is_some() {
                let mut bytes = macros::join_buffer(&[
                    macros::from_text("Hola, que tal?").unwrap(),
                    macros::from_text("{KC_LCTL,KC_C}").unwrap(),
                    macros::from_text("git status{KC_ENT}").unwrap(),
                    macros::from_text("Saludos,{KC_ENT}Javier").unwrap(),
                ]);
                bytes.resize(1024, 0);
                let _ = tx.send(Msg::Macros(Ok(MacroBuffer { count: 16, size: 1024, bytes })));
                return;
            }
            let r = Via::open_auto(debug).and_then(|mut v| v.read_macros());
            let _ = tx.send(Msg::Macros(r.map_err(|e| format!("{e:#}"))));
        });
    }

    pub(super) fn macros_loaded(&mut self, r: Result<MacroBuffer, String>) {
        self.macros.loading = false;
        match r {
            Ok(b) if b.count == 0 || b.size == 0 => {
                let e = "Este firmware no tiene macros (informa 0 macros o 0 bytes).".to_string();
                self.macros.error = Some(e.clone());
                self.warn(e);
            }
            Ok(b) => {
                self.macros.set_buffer(&b);
                self.macros.error = None;
                self.keys.macro_count = b.count.min(16);
                let demo = cfg!(debug_assertions) && std::env::var_os("CIDOO_DEMO_KEYMAP").is_some();
                if !self.macros.backed_up && !demo {
                    match save_backup(&self.macros.saved, Some(&b.bytes), "macros-respaldo") {
                        Ok(p) => {
                            self.macros.backed_up = true;
                            self.info(format!("Respaldo automático de las macros: {}", p.display()));
                        }
                        Err(e) => self.warn(format!("No pude guardar el respaldo de las macros: {e:#}")),
                    }
                }
                self.macros.interrupted = b.interrupted();
                if b.interrupted() {
                    self.warn("Una escritura anterior de macros quedó a medias: el teclado las ignora hasta que pulses «Guardar».");
                }
                let used = self.macros.saved.iter().filter(|t| !t.is_empty()).count();
                self.ok(format!("Macros leídas: {used} de {} en uso, {} bytes de espacio.", b.count, b.size));
            }
            Err(e) => {
                self.macros.error = Some(e.clone());
                self.warn(e);
            }
        }
    }

    pub fn macros_save(&mut self) {
        self.macros.editing = false;
        if !self.macros.loaded() {
            self.warn("Primero lee las macros del teclado.");
            return;
        }
        if !self.macros.any_dirty() && !self.macros.interrupted {
            self.info("No hay cambios que guardar.");
            return;
        }
        let data = match self.macros.encode() {
            Ok(d) => d,
            Err((i, e)) => {
                self.macros.select(i);
                self.error(format!("Macro M{i}: {e}"));
                return;
            }
        };
        if data.len() > self.macros.size {
            self.error(format!("Las macros ocupan {} bytes y el teclado tiene {}.", data.len(), self.macros.size));
            return;
        }
        let r = Via::open_auto(self.debug).and_then(|mut v| v.write_macros(&data));
        match r {
            Ok(()) => {
                let n = (0..self.macros.count).filter(|&i| self.macros.dirty(i)).count();
                self.macros.saved = self.macros.drafts.clone();
                self.macros.interrupted = false;
                self.ok(format!("Macros guardadas en el teclado ({n} cambiadas, {} bytes).", data.len()));
            }
            Err(e) => {
                self.macros.interrupted = true;
                self.error(format!("{e:#}. Tus borradores siguen aquí: vuelve a pulsar «Guardar»."));
            }
        }
    }

    pub fn macros_export(&mut self) {
        if !self.macros.loaded() {
            self.warn("Primero lee las macros del teclado.");
            return;
        }
        match save_backup(&self.macros.drafts, None, "macros") {
            Ok(p) => self.ok(format!("Macros exportadas a {}", p.display())),
            Err(e) => self.error(format!("No pude exportar: {e:#}")),
        }
    }

    /// Load a backup into the drafts; nothing is written until "Guardar".
    pub(super) fn macros_restore_file(&mut self, path: &Path) {
        let r = std::fs::read_to_string(path).map_err(anyhow::Error::from).and_then(|t| texts_from_json(&t));
        match r {
            Ok(mut texts) => {
                if texts.len() > self.macros.count {
                    self.warn(format!(
                        "El respaldo tiene {} macros y el teclado {}: sobran las últimas.",
                        texts.len(),
                        self.macros.count
                    ));
                }
                texts.resize(self.macros.count, String::new());
                if let Some(i) = texts.iter().position(|t| macros::from_text(t).is_err()) {
                    self.error(format!("{}: la macro M{i} no es válida.", path.display()));
                    return;
                }
                self.macros.drafts = texts;
                self.macros.cursor_end();
                self.ok(format!("Cargado {}. Revisa y pulsa «Guardar» para escribirlo.", path.display()));
            }
            Err(e) => self.error(format!("{}: {e:#}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(texts: &[&str]) -> MacrosState {
        let saved: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        MacrosState { count: saved.len(), size: 64, drafts: saved.clone(), saved, ..Default::default() }
    }

    #[test]
    fn editing_handles_multibyte_characters() {
        let mut m = state(&["ao"]);
        m.cursor = 1;
        m.insert("ñ");
        assert_eq!(m.current(), "año");
        assert!(m.dirty(0));
        m.backspace();
        assert_eq!(m.current(), "ao");
        m.cursor_home();
        m.delete();
        assert_eq!(m.current(), "o");
        m.move_cursor(-5);
        assert_eq!(m.cursor, 0);
    }

    #[test]
    fn encode_reports_the_broken_macro() {
        let mut m = state(&["ok", "x"]);
        m.drafts[1] = "{KC_NOPE}".into();
        assert_eq!(m.encode().unwrap_err().0, 1);
        m.drafts[1] = "{KC_ENT}".into();
        assert_eq!(m.encode().unwrap(), vec![b'o', b'k', 0, 1, 0x28, 0]);
    }

    #[test]
    fn steps_read_like_sentences() -> Result<(), String> {
        let s = steps("Hola{KC_LCTL,KC_V}ñ").unwrap();
        assert_eq!(s[0], "Escribe «Hola»");
        assert!(s[1].starts_with("Pulsa ") && s[1].contains(" + "), "{}", s[1]);
        assert_eq!(s[2], "Escribe «ñ»");
        assert!(steps("{+KC_LSFT}")?.first().is_some_and(|s| s.starts_with("Mantiene")));
        Ok(())
    }

    #[test]
    fn backup_round_trip() {
        let texts = vec!["a{KC_ENT}".to_string(), String::new()];
        let v = backup_json(&texts, Some(&[1, 0x28, 0])).to_string();
        assert_eq!(texts_from_json(&v).unwrap(), texts);
    }
}
