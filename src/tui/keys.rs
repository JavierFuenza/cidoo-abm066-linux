//! "Teclas" tab: read, edit, back up and restore the VIA keymap.

use std::path::{Path, PathBuf};
use std::thread;

use anyhow::{bail, Context, Result};
use chrono::Local;
use serde_json::{json, Value};

use super::app::{App, Msg};
use crate::keycodes::{self, Category};
use crate::layout::{self, Layout};
use crate::via::{Keymap, Via};

pub struct KeysState {
    pub layout: Layout,
    pub keymap: Option<Keymap>,
    pub error: Option<String>,
    pub loading: bool,
    pub layer: usize,
    pub selected: Option<(u8, u8)>,
    pub category: Category,
    pub palette_scroll: usize,
    /// Macros the firmware has (from the Macros tab; 16 until read).
    pub macro_count: u8,
    undo: Vec<(usize, u8, u8, u16)>,
    backed_up: bool,
    /// Keymap loaded from a file, waiting for confirmation.
    pub pending_restore: Option<(PathBuf, Keymap)>,
}

impl Default for KeysState {
    fn default() -> Self {
        KeysState {
            layout: layout::abm066(),
            keymap: None,
            error: None,
            loading: false,
            layer: 0,
            selected: None,
            category: Category::Basic,
            palette_scroll: 0,
            macro_count: 16,
            undo: vec![],
            backed_up: false,
            pending_restore: None,
        }
    }
}

impl KeysState {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn describe(&self, code: u16) -> (String, String) {
        keycodes::describe(code, &self.layout.custom_keycodes)
    }

    pub fn palette(&self) -> Vec<(u16, String, String)> {
        let layers = self.keymap.as_ref().map(|k| k.layers.len() as u8).unwrap_or(4);
        keycodes::palette(self.category, layers, self.macro_count, &self.layout.custom_keycodes)
    }

    /// Number of keys that differ between the current keymap and `other`.
    pub fn diff_count(&self, other: &Keymap) -> usize {
        let Some(cur) = &self.keymap else { return 0 };
        cur.layers.iter().flatten().zip(other.layers.iter().flatten()).filter(|(a, b)| a != b).count()
    }
}

pub fn to_json(k: &Keymap) -> Value {
    json!({
        "keyboard": "CIDOO ABM066",
        "via_protocol": k.protocol,
        "rows": k.rows,
        "cols": k.cols,
        "layers": k.layers,
    })
}

pub fn from_json(text: &str, expect: &Keymap) -> Result<Keymap> {
    let v: Value = serde_json::from_str(text).context("no es un archivo JSON válido")?;
    let rows = v["rows"].as_u64().context("falta «rows»")? as u8;
    let cols = v["cols"].as_u64().context("falta «cols»")? as u8;
    if (rows, cols) != (expect.rows, expect.cols) {
        bail!("el respaldo es de una matriz {rows}x{cols}, el teclado es {}x{}", expect.rows, expect.cols);
    }
    let layers: Vec<Vec<u16>> = serde_json::from_value(v["layers"].clone()).context("«layers» inválido")?;
    if layers.len() != expect.layers.len() || layers.iter().any(|l| l.len() != rows as usize * cols as usize) {
        bail!("el respaldo no tiene la misma cantidad de capas o teclas que el teclado");
    }
    Ok(Keymap { protocol: expect.protocol, rows, cols, layers })
}

fn save_json(k: &Keymap, prefix: &str) -> Result<PathBuf> {
    let dir = crate::data_dir().context("no encuentro ~/.local/share")?;
    let path = dir.join(format!("{prefix}-{}.json", Local::now().format("%Y%m%d-%H%M%S")));
    std::fs::write(&path, serde_json::to_string_pretty(&to_json(k))?)?;
    Ok(path)
}

impl App {
    pub fn keys_read(&mut self) {
        if self.keys.loading {
            return;
        }
        self.keys.loading = true;
        let tx = self.tx.clone();
        let debug = self.debug;
        let (rows, cols) = (self.keys.layout.rows, self.keys.layout.cols);
        thread::spawn(move || {
            #[cfg(debug_assertions)]
            if std::env::var_os("CIDOO_DEMO_KEYMAP").is_some() {
                // development aid: a fake keymap to work on the UI without the keyboard
                let n = rows as usize * cols as usize;
                let layers = (0..4u16).map(|l| (0..n as u16).map(|i| if l == 0 { 0x04 + i % 36 } else { 1 }).collect()).collect();
                let _ = tx.send(Msg::Keymap(Ok(Keymap { protocol: 9, rows, cols, layers })));
                return;
            }
            let r = Via::open_auto(debug).and_then(|mut v| v.read_keymap(rows, cols));
            let _ = tx.send(Msg::Keymap(r.map_err(|e| format!("{e:#}"))));
        });
    }

    pub(super) fn keys_loaded(&mut self, r: Result<Keymap, String>) {
        self.keys.loading = false;
        match r {
            Ok(k) => {
                let n = k.layers.len();
                let demo = cfg!(debug_assertions) && std::env::var_os("CIDOO_DEMO_KEYMAP").is_some();
                if !self.keys.backed_up && !demo {
                    match save_json(&k, "keymap-respaldo") {
                        Ok(p) => {
                            self.keys.backed_up = true;
                            self.info(format!("Respaldo automático del mapa de teclas: {}", p.display()));
                        }
                        Err(e) => self.warn(format!("No pude guardar el respaldo: {e:#}")),
                    }
                }
                self.keys.layer = self.keys.layer.min(n.saturating_sub(1));
                self.keys.keymap = Some(k);
                self.keys.error = None;
                self.ok(format!("Mapa de teclas leído: {n} capas."));
            }
            Err(e) => {
                self.keys.error = Some(e.clone());
                self.warn(e);
            }
        }
    }

    /// Write one key now and verify it, like VIA does.
    pub fn keys_assign(&mut self, code: u16) {
        let Some((row, col)) = self.keys.selected else {
            self.warn("Primero haz clic en una tecla del dibujo.");
            return;
        };
        let layer = self.keys.layer;
        let Some(old) = self.keys.keymap.as_ref().and_then(|k| k.get(layer, row, col)) else { return };
        if old == code {
            return;
        }
        match self.write_key(layer, row, col, code) {
            Ok(stored) => {
                self.keys.undo.push((layer, row, col, old));
                let (old_l, _) = self.keys.describe(old);
                let (new_l, new_name) = self.keys.describe(stored);
                if stored == code {
                    self.ok(format!("Capa {layer}, tecla {row},{col}: {old_l} → {new_l} ({new_name})"));
                } else {
                    let (want, _) = self.keys.describe(code);
                    self.warn(format!("El firmware no aceptó {want}; la tecla quedó como {new_l}."));
                }
            }
            Err(e) => self.error(format!("{e:#}")),
        }
    }

    fn write_key(&mut self, layer: usize, row: u8, col: u8, code: u16) -> Result<u16> {
        let mut via = Via::open_auto(self.debug)?;
        let stored = via.set_key(layer as u8, row, col, code)?;
        if let Some(k) = self.keys.keymap.as_mut() {
            k.set(layer, row, col, stored);
        }
        Ok(stored)
    }

    pub fn keys_undo(&mut self) {
        let Some((layer, row, col, code)) = self.keys.undo.pop() else {
            self.info("No hay cambios para deshacer.");
            return;
        };
        match self.write_key(layer, row, col, code) {
            Ok(_) => {
                let (l, _) = self.keys.describe(code);
                self.keys.layer = layer;
                self.keys.selected = Some((row, col));
                self.ok(format!("Deshecho: capa {layer}, tecla {row},{col} vuelve a {l}."));
            }
            Err(e) => {
                self.keys.undo.push((layer, row, col, code));
                self.error(format!("{e:#}"));
            }
        }
    }

    pub fn keys_export(&mut self) {
        let Some(k) = &self.keys.keymap else {
            self.warn("Primero lee el mapa de teclas.");
            return;
        };
        match save_json(k, "keymap") {
            Ok(p) => self.ok(format!("Mapa exportado a {}", p.display())),
            Err(e) => self.error(format!("No pude exportar: {e:#}")),
        }
    }

    /// A backup file was chosen: validate it and ask before writing.
    pub(super) fn keys_restore_file(&mut self, path: &Path) {
        let Some(cur) = &self.keys.keymap else {
            self.warn("Primero lee el mapa de teclas.");
            return;
        };
        let r = std::fs::read_to_string(path).map_err(anyhow::Error::from).and_then(|t| from_json(&t, cur));
        match r {
            Ok(k) => {
                let n = self.keys.diff_count(&k);
                if n == 0 {
                    self.info("Ese respaldo es igual al mapa actual: no hay nada que cambiar.");
                    return;
                }
                self.keys.pending_restore = Some((path.to_owned(), k));
                self.confirm = Some(super::app::Confirm::RestoreKeymap);
            }
            Err(e) => self.error(format!("{}: {e:#}", path.display())),
        }
    }

    pub(super) fn keys_restore_apply(&mut self) {
        let Some((path, target)) = self.keys.pending_restore.take() else { return };
        let Some(cur) = self.keys.keymap.clone() else { return };
        let mut changed = 0;
        let mut rejected = 0;
        for (layer, (a, b)) in cur.layers.iter().zip(&target.layers).enumerate() {
            for (i, (&old, &new)) in a.iter().zip(b).enumerate() {
                if old == new {
                    continue;
                }
                let (row, col) = ((i / cur.cols as usize) as u8, (i % cur.cols as usize) as u8);
                match self.write_key(layer, row, col, new) {
                    Ok(stored) if stored == new => changed += 1,
                    Ok(_) => rejected += 1,
                    Err(e) => {
                        self.error(format!("Restauración detenida tras {changed} teclas: {e:#}"));
                        return;
                    }
                }
            }
        }
        self.keys.undo.clear();
        self.ok(format!("Restaurado {}: {changed} teclas cambiadas.", path.display()));
        if rejected > 0 {
            self.warn(format!("{rejected} teclas no fueron aceptadas por el firmware."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_round_trip() {
        let k = Keymap { protocol: 9, rows: 2, cols: 2, layers: vec![vec![4, 5, 6, 0x64], vec![1, 1, 0x5101, 0]] };
        let text = serde_json::to_string(&to_json(&k)).unwrap();
        assert_eq!(from_json(&text, &k).unwrap(), k);
    }

    #[test]
    fn backup_for_other_matrix_is_rejected() {
        let k = Keymap { protocol: 9, rows: 2, cols: 2, layers: vec![vec![0; 4]] };
        let other = Keymap { protocol: 9, rows: 1, cols: 4, layers: vec![vec![0; 4]] };
        let text = serde_json::to_string(&to_json(&other)).unwrap();
        assert!(from_json(&text, &k).is_err());
    }
}
