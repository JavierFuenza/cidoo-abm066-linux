//! VIA raw-HID protocol (usage page 0xFF60, usage 0x61): keymap and layers.
//!
//! Reports are 32 bytes. Linux hidraw needs a leading report id 0 on
//! writes; reads come back without it. The keyboard echoes the command in
//! byte 0 and answers 0xFF to commands it does not implement.
//!
//! Reference: the-via/app src/utils/keyboard-api.ts.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};

use crate::protocol::{find_interface, hex, poll_readable, PID_WIRED};

pub const PID_DONGLE: u16 = 0x5088;
const VIA_DESCRIPTOR_MARK: &str = "0660ff0961"; // usage page 0xFF60, usage 0x61
const REPORT: usize = 32;
const TIMEOUT: Duration = Duration::from_millis(1000);
/// Keycode bytes per get/set-buffer request (VIA's own limit).
const BUFFER_CHUNK: usize = 28;
const UNHANDLED: u8 = 0xFF;

mod cmd {
    pub const GET_PROTOCOL_VERSION: u8 = 0x01;
    pub const GET_KEYCODE: u8 = 0x04;
    pub const SET_KEYCODE: u8 = 0x05;
    pub const LIGHTING_SET: u8 = 0x07;
    pub const LIGHTING_GET: u8 = 0x08;
    pub const LIGHTING_SAVE: u8 = 0x09;
    pub const MACRO_GET_COUNT: u8 = 0x0C;
    pub const MACRO_GET_BUFFER_SIZE: u8 = 0x0D;
    pub const MACRO_GET_BUFFER: u8 = 0x0E;
    pub const MACRO_SET_BUFFER: u8 = 0x0F;
    pub const MACRO_RESET: u8 = 0x10;
    pub const GET_LAYER_COUNT: u8 = 0x11;
    pub const GET_BUFFER: u8 = 0x12;
}

pub struct Via {
    file: File,
    debug: bool,
}

/// The whole dynamic keymap: `codes[layer][row * cols + col]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap {
    pub protocol: u16,
    pub rows: u8,
    pub cols: u8,
    pub layers: Vec<Vec<u16>>,
}

impl Keymap {
    pub fn get(&self, layer: usize, row: u8, col: u8) -> Option<u16> {
        self.layers.get(layer)?.get(row as usize * self.cols as usize + col as usize).copied()
    }

    pub fn set(&mut self, layer: usize, row: u8, col: u8, code: u16) {
        let cols = self.cols as usize;
        if let Some(slot) = self.layers.get_mut(layer).and_then(|l| l.get_mut(row as usize * cols + col as usize)) {
            *slot = code;
        }
    }
}

pub fn find() -> Option<PathBuf> {
    find_interface(&[PID_WIRED, PID_DONGLE], VIA_DESCRIPTOR_MARK)
}

impl Via {
    pub fn open_auto(debug: bool) -> Result<Self> {
        let path = find().ok_or_else(|| {
            anyhow!("no encuentro la interfaz VIA del teclado (¿está conectado por cable o con el dongle?)")
        })?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .with_context(|| format!("no puedo abrir {} (¿falta la regla udev?)", path.display()))?;
        Ok(Via { file, debug })
    }

    /// Send one command and return the 32-byte answer.
    fn command(&mut self, command: u8, args: &[u8]) -> Result<[u8; REPORT]> {
        debug_assert!(args.len() < REPORT);
        // throw away stale reports (e.g. answers meant for VIA in a browser)
        while poll_readable(&self.file, Duration::ZERO)? {
            let mut junk = [0u8; 64];
            let _ = self.file.read(&mut junk)?;
        }
        let mut out = [0u8; REPORT + 1];
        out[1] = command;
        out[2..2 + args.len()].copy_from_slice(args);
        if self.debug {
            eprintln!("via > {}", hex(&out[1..]));
        }
        self.file.write_all(&out)?;

        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !poll_readable(&self.file, left)? {
                bail!("el teclado no respondió al comando VIA 0x{command:02X}");
            }
            let mut buf = [0u8; 64];
            let n = self.file.read(&mut buf)?;
            if self.debug {
                eprintln!("via < {}", hex(&buf[..n]));
            }
            if n < REPORT {
                continue;
            }
            if buf[0] == UNHANDLED {
                bail!("el firmware no implementa el comando VIA 0x{command:02X}");
            }
            if buf[0] == command {
                let mut r = [0u8; REPORT];
                r.copy_from_slice(&buf[..REPORT]);
                return Ok(r);
            }
        }
    }

    pub fn protocol_version(&mut self) -> Result<u16> {
        let r = self.command(cmd::GET_PROTOCOL_VERSION, &[])?;
        Ok(u16::from_be_bytes([r[1], r[2]]))
    }

    pub fn layer_count(&mut self) -> Result<u8> {
        let r = self.command(cmd::GET_LAYER_COUNT, &[])?;
        Ok(r[1])
    }

    pub fn read_keymap(&mut self, rows: u8, cols: u8) -> Result<Keymap> {
        let protocol = self.protocol_version()?;
        if protocol < 9 {
            bail!("protocolo VIA {protocol} no soportado (se esperaba 9 o más)");
        }
        let layers = self.layer_count()?;
        if layers == 0 || layers > 16 {
            bail!("el teclado informó {layers} capas, un valor inválido");
        }
        let per_layer = rows as usize * cols as usize * 2;
        let total = per_layer * layers as usize;
        let mut bytes = Vec::with_capacity(total);
        while bytes.len() < total {
            let off = bytes.len();
            let size = BUFFER_CHUNK.min(total - off);
            let [hi, lo] = (off as u16).to_be_bytes();
            let r = self.command(cmd::GET_BUFFER, &[hi, lo, size as u8])?;
            if r[1] != hi || r[2] != lo {
                bail!("respuesta VIA para otra posición del mapa ({:02X}{:02X} en vez de {hi:02X}{lo:02X})", r[1], r[2]);
            }
            bytes.extend_from_slice(&r[4..4 + size]);
        }
        let codes: Vec<u16> = bytes.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        let layers = codes.chunks(per_layer / 2).map(<[u16]>::to_vec).collect();
        Ok(Keymap { protocol, rows, cols, layers })
    }

    pub fn get_key(&mut self, layer: u8, row: u8, col: u8) -> Result<u16> {
        let r = self.command(cmd::GET_KEYCODE, &[layer, row, col])?;
        Ok(u16::from_be_bytes([r[4], r[5]]))
    }

    /// Write one key and read it back. Returns what the firmware stored,
    /// which differs from `code` when it rejects that kind of keycode.
    pub fn set_key(&mut self, layer: u8, row: u8, col: u8, code: u16) -> Result<u16> {
        let [hi, lo] = code.to_be_bytes();
        self.command(cmd::SET_KEYCODE, &[layer, row, col, hi, lo])?;
        self.get_key(layer, row, col)
    }
}

/// The macro buffer: how many macros there are, its size, its contents.
#[derive(Clone, Debug, PartialEq)]
pub struct MacroBuffer {
    pub count: u8,
    pub size: u16,
    pub bytes: Vec<u8>,
}

impl MacroBuffer {
    /// The last byte stays non-zero when a write was interrupted; the
    /// firmware then ignores every macro.
    pub fn interrupted(&self) -> bool {
        self.bytes.last().is_some_and(|&b| b != 0)
    }
}

impl Via {
    /// Macros are stored differently from protocol 11 on.
    fn check_macro_protocol(&mut self) -> Result<()> {
        let p = self.protocol_version()?;
        if p >= 11 {
            bail!("este firmware usa el protocolo VIA {p}, con otro formato de macros que este programa no soporta");
        }
        Ok(())
    }

    pub fn read_macros(&mut self) -> Result<MacroBuffer> {
        self.check_macro_protocol()?;
        let count = self.command(cmd::MACRO_GET_COUNT, &[])?[1];
        let r = self.command(cmd::MACRO_GET_BUFFER_SIZE, &[])?;
        let size = u16::from_be_bytes([r[1], r[2]]);
        let mut bytes = Vec::with_capacity(size as usize);
        while bytes.len() < size as usize {
            let off = bytes.len();
            let n = BUFFER_CHUNK.min(size as usize - off);
            let [hi, lo] = (off as u16).to_be_bytes();
            let r = self.command(cmd::MACRO_GET_BUFFER, &[hi, lo, n as u8])?;
            if r[1] != hi || r[2] != lo {
                bail!("respuesta VIA para otra posición de las macros");
            }
            bytes.extend_from_slice(&r[4..4 + n]);
        }
        Ok(MacroBuffer { count, size, bytes })
    }

    fn macro_write_chunk(&mut self, offset: usize, data: &[u8]) -> Result<()> {
        let [hi, lo] = (offset as u16).to_be_bytes();
        let mut args = vec![hi, lo, data.len() as u8];
        args.extend_from_slice(data);
        self.command(cmd::MACRO_SET_BUFFER, &args)?;
        Ok(())
    }

    /// Replace the whole macro buffer the way VIA does: clear it, mark the
    /// last byte as "write in progress", write, unmark, then read back.
    /// Unlike VIA, a failed write keeps the mark, so the firmware ignores
    /// the half-written macros instead of running them.
    pub fn write_macros(&mut self, data: &[u8]) -> Result<()> {
        if data.last() != Some(&0) {
            bail!("el búfer de macros debe terminar en 0");
        }
        self.check_macro_protocol()?;
        let r = self.command(cmd::MACRO_GET_BUFFER_SIZE, &[])?;
        let size = u16::from_be_bytes([r[1], r[2]]) as usize;
        if size == 0 {
            bail!("este firmware no tiene espacio para macros");
        }
        if data.len() > size {
            bail!("las macros ocupan {} bytes y el teclado tiene {size}", data.len());
        }
        self.command(cmd::MACRO_RESET, &[])?;
        let last = size - 1;
        self.macro_write_chunk(last, &[0xff])?;
        for (i, chunk) in data.chunks(BUFFER_CHUNK).enumerate() {
            self.macro_write_chunk(i * BUFFER_CHUNK, chunk)
                .context("la escritura quedó a medias; el teclado ignorará las macros hasta guardarlas de nuevo")?;
        }
        self.macro_write_chunk(last, &[0x00])?;
        let back = self.read_macros()?;
        if back.bytes.get(..data.len()) != Some(data) || back.bytes.last() != Some(&0) {
            bail!("las macros leídas de vuelta no coinciden con lo escrito");
        }
        Ok(())
    }
}

/// QMK rgblight values (the definition says `"extends": "qmk_rgblight"`).
pub mod light {
    pub const BRIGHTNESS: u8 = 0x80;
    pub const EFFECT: u8 = 0x81;
    pub const EFFECT_SPEED: u8 = 0x82;
    /// Two bytes: hue, saturation.
    pub const COLOR: u8 = 0x83;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lighting {
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub sat: u8,
}

impl Via {
    pub fn lighting_get(&mut self, id: u8, n: usize) -> Result<Vec<u8>> {
        let r = self.command(cmd::LIGHTING_GET, &[id])?;
        if r[1] != id {
            bail!("respuesta de luces para otro valor (0x{:02X})", r[1]);
        }
        Ok(r[2..2 + n].to_vec())
    }

    pub fn read_lighting(&mut self) -> Result<Lighting> {
        let color = self.lighting_get(light::COLOR, 2)?;
        Ok(Lighting {
            brightness: self.lighting_get(light::BRIGHTNESS, 1)?[0],
            effect: self.lighting_get(light::EFFECT, 1)?[0],
            speed: self.lighting_get(light::EFFECT_SPEED, 1)?[0],
            hue: color[0],
            sat: color[1],
        })
    }

    /// Set a value and save it to the keyboard's memory, as VIA does.
    pub fn lighting_set(&mut self, id: u8, values: &[u8]) -> Result<()> {
        let mut args = vec![id];
        args.extend_from_slice(values);
        self.command(cmd::LIGHTING_SET, &args)?;
        self.command(cmd::LIGHTING_SAVE, &[])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keymap_indexing_is_row_major() {
        let mut k = Keymap { protocol: 9, rows: 2, cols: 3, layers: vec![vec![0; 6], vec![0; 6]] };
        k.set(1, 1, 2, 0x0004);
        assert_eq!(k.layers[1][5], 0x0004);
        assert_eq!(k.get(1, 1, 2), Some(0x0004));
        assert_eq!(k.get(2, 0, 0), None);
    }
}
