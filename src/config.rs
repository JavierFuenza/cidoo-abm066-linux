//! The keyboard's 48-byte screen/clock config record (slot 0, offset 0).
//!
//!   33      active selector      always preserved
//!   34      GIF1 (Custom1) frame count
//!   35..41  clock, packed BCD: s, min, h, weekday (0 = Sunday), day, month, yy
//!   43..44  global frame interval in ms, little endian
//!   46      GIF2 (Custom2) frame count
//!
//! The Windows tool always starts from the record read off the device and only
//! overwrites selected fields; we do the same and refuse any other change.

use std::fmt;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, Timelike};

use crate::protocol::{cmd, simple, with_payload, Device, Xfer};

pub const RECORD_SIZE: usize = 48;
const SLOT_OFFSET: u32 = 0;

pub const OFF_SELECTOR: usize = 33;
pub const OFF_GIF1_COUNT: usize = 34;
pub const OFF_TIME: usize = 35;
pub const TIME_SIZE: usize = 7;
pub const OFF_INTERVAL: usize = 43;
pub const OFF_GIF2_COUNT: usize = 46;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Record(pub [u8; RECORD_SIZE]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Gif1Count,
    Gif2Count,
    Clock,
    Interval,
}

impl Field {
    fn offsets(self) -> &'static [usize] {
        match self {
            Field::Gif1Count => &[OFF_GIF1_COUNT],
            Field::Gif2Count => &[OFF_GIF2_COUNT],
            Field::Clock => &[35, 36, 37, 38, 39, 40, 41],
            Field::Interval => &[OFF_INTERVAL, OFF_INTERVAL + 1],
        }
    }
}

pub fn label(offset: usize) -> &'static str {
    match offset {
        OFF_SELECTOR => "selector",
        OFF_GIF1_COUNT => "cuadros Custom1",
        OFF_GIF2_COUNT => "cuadros Custom2",
        35..=41 => "reloj",
        43 | 44 => "intervalo",
        _ => "desconocido",
    }
}

fn bcd(n: u32) -> u8 {
    (((n / 10) << 4) | (n % 10)) as u8
}

fn unbcd(b: u8) -> Option<u32> {
    let (hi, lo) = ((b >> 4) as u32, (b & 0x0F) as u32);
    (hi <= 9 && lo <= 9).then_some(hi * 10 + lo)
}

impl Record {
    pub fn gif1_frames(&self) -> u8 {
        self.0[OFF_GIF1_COUNT]
    }
    pub fn gif2_frames(&self) -> u8 {
        self.0[OFF_GIF2_COUNT]
    }
    pub fn interval_ms(&self) -> u16 {
        u16::from_le_bytes([self.0[OFF_INTERVAL], self.0[OFF_INTERVAL + 1]])
    }

    /// The last time written to the keyboard (the record does not tick).
    pub fn clock(&self) -> Option<NaiveDateTime> {
        let t = &self.0[OFF_TIME..OFF_TIME + TIME_SIZE];
        let date = NaiveDate::from_ymd_opt(2000 + unbcd(t[6])? as i32, unbcd(t[5])?, unbcd(t[4])?)?;
        date.and_hms_opt(unbcd(t[2])?, unbcd(t[1])?, unbcd(t[0])?)
    }

    pub fn with_clock(mut self, when: NaiveDateTime) -> Self {
        let t = [
            bcd(when.second()),
            bcd(when.minute()),
            bcd(when.hour()),
            when.weekday().num_days_from_sunday() as u8,
            bcd(when.day()),
            bcd(when.month()),
            bcd(when.year().rem_euclid(100) as u32),
        ];
        self.0[OFF_TIME..OFF_TIME + TIME_SIZE].copy_from_slice(&t);
        self
    }

    pub fn with_frames(mut self, gif1: u8, gif2: u8) -> Self {
        self.0[OFF_GIF1_COUNT] = gif1;
        self.0[OFF_GIF2_COUNT] = gif2;
        self
    }

    pub fn with_interval(mut self, ms: u16) -> Self {
        self.0[OFF_INTERVAL..OFF_INTERVAL + 2].copy_from_slice(&ms.to_le_bytes());
        self
    }

    /// The record with the clock bytes zeroed, for comparisons.
    pub fn stable(&self) -> [u8; RECORD_SIZE] {
        let mut r = self.0;
        r[OFF_TIME..OFF_TIME + TIME_SIZE].fill(0);
        r
    }

    pub fn diff(&self, other: &Record) -> Vec<(usize, u8, u8)> {
        (0..RECORD_SIZE).filter(|&i| self.0[i] != other.0[i]).map(|i| (i, self.0[i], other.0[i])).collect()
    }

    /// Fail unless every changed byte belongs to one of `allowed`.
    pub fn ensure_only(&self, new: &Record, allowed: &[Field]) -> Result<()> {
        let ok: Vec<usize> = allowed.iter().flat_map(|f| f.offsets().iter().copied()).collect();
        for (i, a, b) in self.diff(new) {
            if !ok.contains(&i) {
                bail!("comprobación interna: el byte {i} ({}) cambiaría de {a:02x} a {b:02x}", label(i));
            }
        }
        Ok(())
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let clock = self.clock().map(|c| c.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_else(|| "inválida".into());
        write!(
            f,
            "Custom1 {} cuadros · Custom2 {} cuadros · {} ms/cuadro · hora {}",
            self.gif1_frames(),
            self.gif2_frames(),
            self.interval_ms(),
            clock
        )
    }
}

/// Read the record in 4-byte chunks (the screen collection's input report is
/// only 8 bytes long).
pub fn read(dev: &mut Device) -> Result<Record> {
    let mut rec = [0u8; RECORD_SIZE];
    for pos in (0..RECORD_SIZE).step_by(4) {
        let p = with_payload(cmd::READ_CONFIG, 4, SLOT_OFFSET + pos as u32, 2, &[]);
        let resp = dev
            .transfer(&p, Xfer { check_status: false, ..Default::default() })
            .with_context(|| format!("leyendo la configuración (offset {pos})"))?;
        if resp.len() >= p.len() && resp[..] == p[..] {
            bail!("el teclado devolvió la misma petición: interfaz HID equivocada");
        }
        if resp.len() < 8 {
            bail!("respuesta corta del teclado ({} bytes)", resp.len());
        }
        rec[pos..pos + 4].copy_from_slice(&resp[4..8]);
    }
    if rec.iter().all(|&b| b == 0) {
        bail!("la configuración leída está toda en cero; no sigo");
    }
    Ok(Record(rec))
}

/// Write the record (begin, write, commit) and verify it by reading it back.
pub fn write(dev: &mut Device, rec: &Record) -> Result<()> {
    dev.transfer(&simple(cmd::BEGIN), Xfer::default()).context("iniciando escritura")?;
    let p = with_payload(cmd::WRITE_CONFIG, RECORD_SIZE as u8, SLOT_OFFSET, 2, &rec.0);
    dev.transfer(&p, Xfer::default()).context("escribiendo la configuración")?;
    sleep(Duration::from_millis(10)); // the Windows tool waits ~10 ms before commit
    dev.transfer(&simple(cmd::COMMIT), Xfer::default()).context("confirmando la escritura")?;
    sleep(Duration::from_millis(100));
    let back = read(dev).context("releyendo la configuración")?;
    if back.stable() != rec.stable() {
        bail!("la configuración releída no coincide con la escrita: {back}");
    }
    Ok(())
}

/// Write only the clock, from the PC's local time.
pub fn sync_clock(dev: &mut Device) -> Result<(Record, Record)> {
    let current = read(dev)?;
    let new = current.with_clock(Local::now().naive_local());
    current.ensure_only(&new, &[Field::Clock])?;
    write(dev, &new)?;
    Ok((current, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Record read from the user's keyboard on 2026-12-24 after the Windows
    // tool synced the clock (Thursday 10:39:43).
    const REAL: [u8; 48] = [
        0x00, 0x04, 0x03, 0x02, 0x00, 0x00, 0xff, 0xff, 0x00, 0x06, 0, 0, 0, 0, 0, 0, //
        0, 0, 0, 0, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, //
        0x00, 0x01, 0x08, 0x43, 0x39, 0x10, 0x04, 0x24, 0x12, 0x26, 0x00, 0x64, 0x00, 0x00, 0x01, 0x00,
    ];

    #[test]
    fn decodes_real_record() {
        let r = Record(REAL);
        assert_eq!(r.gif1_frames(), 8);
        assert_eq!(r.gif2_frames(), 1);
        assert_eq!(r.interval_ms(), 100);
        assert_eq!(r.clock().unwrap().to_string(), "2026-12-24 10:39:43");
    }

    #[test]
    fn clock_round_trip_uses_sunday_zero_weekday() {
        let when = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap().and_hms_opt(10, 39, 43).unwrap();
        let r = Record([0; 48]).with_clock(when);
        assert_eq!(&r.0[35..42], &REAL[35..42]); // Thursday = 4, same bytes the Windows tool wrote
        assert_eq!(r.clock(), Some(when));
    }

    #[test]
    fn interval_is_little_endian() {
        let r = Record(REAL).with_interval(300);
        assert_eq!(&r.0[43..45], &[0x2c, 0x01]);
        assert_eq!(r.interval_ms(), 300);
    }

    #[test]
    fn guard_rejects_unexpected_changes() {
        let a = Record(REAL);
        let b = a.with_frames(12, 12);
        assert!(a.ensure_only(&b, &[Field::Gif1Count, Field::Gif2Count]).is_ok());
        assert!(a.ensure_only(&b, &[Field::Gif1Count]).is_err());
        let mut c = a;
        c.0[OFF_SELECTOR] = 2;
        assert!(a.ensure_only(&c, &[Field::Gif1Count, Field::Gif2Count, Field::Clock, Field::Interval]).is_err());
    }

    #[test]
    fn stable_ignores_clock() {
        let a = Record(REAL);
        let b = a.with_clock(NaiveDate::from_ymd_opt(2030, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap());
        assert_eq!(a.stable(), b.stable());
        assert_ne!(a, b);
    }
}
