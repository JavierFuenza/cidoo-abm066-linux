//! Custom-image upload, following the Windows tool's order:
//!   config: 0x01 begin, 0x06 write, 0x02 commit, read back and verify
//!   image:  0x23 prepare, 0x21 x N (24-byte chunks), 0x02 commit
//!
//! Custom1 and Custom2 share one image store (Custom1 frames first, then
//! Custom2) that is always rewritten from offset 0, so both are required.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use chrono::Local;

use crate::config::{self, Field, Record};
use crate::frames::{self, Clip, FRAME_BYTES};
use crate::protocol::{cmd, simple, with_payload, Device, Xfer, XferError};

/// 0x18: the constructor default of the Windows sender. 56-byte chunks gave
/// cut/interlaced images in ricardobeat's live tests.
pub const CHUNK: usize = 0x18;
pub const MAX_TOTAL_FRAMES: usize = 200;
const PREPARE_WAIT: Duration = Duration::from_millis(1500);
const RETRIES: usize = 3;

pub struct Plan {
    pub custom1: Clip,
    pub custom2: Clip,
    /// None keeps the interval stored on the keyboard.
    pub interval_ms: Option<u16>,
}

impl Plan {
    pub fn total_frames(&self) -> usize {
        self.custom1.frames.len() + self.custom2.frames.len()
    }
    pub fn payload_len(&self) -> usize {
        self.total_frames() * FRAME_BYTES
    }
    pub fn packets(&self) -> usize {
        self.payload_len().div_ceil(CHUNK)
    }

    /// The config record this plan would write, checked against `current`.
    pub fn patched(&self, current: &Record) -> Result<Record> {
        let (n1, n2) = (self.custom1.frames.len(), self.custom2.frames.len());
        if n1 == 0 || n2 == 0 || n1 > 255 || n2 > 255 {
            bail!("cantidad de cuadros inválida: {n1} y {n2}");
        }
        if n1 + n2 > MAX_TOTAL_FRAMES {
            bail!("{} cuadros en total superan el límite seguro de {MAX_TOTAL_FRAMES}", n1 + n2);
        }
        let mut new = current.with_frames(n1 as u8, n2 as u8).with_clock(Local::now().naive_local());
        let mut allowed = vec![Field::Gif1Count, Field::Gif2Count, Field::Clock];
        if let Some(ms) = self.interval_ms {
            new = new.with_interval(ms);
            allowed.push(Field::Interval);
        }
        current.ensure_only(&new, &allowed)?;
        Ok(new)
    }
}

pub enum Event {
    Stage(String),
    Progress { sent: usize, total: usize, rate_kib: f64, eta: Duration },
    Done(Record),
    Failed { error: String, image_store_touched: bool },
    Cancelled,
}

/// Runs on a worker thread. Never panics on device errors: every outcome is
/// reported through `tx`.
pub fn upload(mut dev: Device, plan: Plan, cancel: Arc<AtomicBool>, tx: Sender<Event>) {
    let mut touched = false;
    let result = run(&mut dev, &plan, &cancel, &tx, &mut touched);
    let _ = tx.send(match result {
        Ok(Some(rec)) => Event::Done(rec),
        Ok(None) => Event::Cancelled,
        Err(e) => Event::Failed { error: format!("{e:#}"), image_store_touched: touched },
    });
}

fn run(dev: &mut Device, plan: &Plan, cancel: &AtomicBool, tx: &Sender<Event>, touched: &mut bool) -> Result<Option<Record>> {
    let stage = |s: &str| {
        let _ = tx.send(Event::Stage(s.to_owned()));
    };

    stage("Leyendo la configuración del teclado…");
    let current = config::read(dev)?;
    let new = plan.patched(&current)?;
    backup(&current);

    stage("Preparando los cuadros…");
    let mut payload = Vec::with_capacity(plan.payload_len());
    for f in plan.custom1.frames.iter().chain(&plan.custom2.frames) {
        payload.extend_from_slice(&frames::encode(f));
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }

    stage("Escribiendo la configuración…");
    config::write(dev, &new)?;

    stage("Preparando la memoria de imágenes…");
    *touched = true;
    let existing = current.gif1_frames() as u64 + current.gif2_frames() as u64;
    let windows_wait = Duration::from_millis(existing.max(plan.total_frames() as u64) * 300 + 500);
    match dev.transfer(&simple(cmd::IMAGE_PREPARE), Xfer { timeout: PREPARE_WAIT, check_status: false }) {
        Ok(_) => {}
        // The Windows worker ignores the result of 0x23 too; give the flash
        // the time Windows would have waited.
        Err(XferError::Timeout(_)) => sleep(windows_wait.saturating_sub(PREPARE_WAIT)),
        Err(e) => return Err(e.into()),
    }

    let total = plan.packets();
    let start = Instant::now();
    for i in 0..total {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let off = i * CHUNK;
        let chunk = &payload[off..(off + CHUNK).min(payload.len())];
        let p = with_payload(cmd::IMAGE_DATA, chunk.len() as u8, off as u32, 3, chunk);
        send_with_retry(dev, &p).with_context(|| format!("enviando el trozo {}/{total}", i + 1))?;
        if off == 0 {
            sleep(Duration::from_millis(500)); // the Windows tool waits after the first chunk
        }
        if (i + 1) % 200 == 0 || i + 1 == total {
            let el = start.elapsed().as_secs_f64().max(0.001);
            let sent_bytes = ((i + 1) * CHUNK) as f64;
            let _ = tx.send(Event::Progress {
                sent: i + 1,
                total,
                rate_kib: sent_bytes / 1024.0 / el,
                eta: Duration::from_secs_f64(el / (i + 1) as f64 * (total - i - 1) as f64),
            });
        }
    }

    stage("Confirmando…");
    sleep(Duration::from_millis(10));
    dev.transfer(&simple(cmd::COMMIT), Xfer::default()).context("confirmando las imágenes")?;
    Ok(Some(new))
}

/// Image chunks carry their own offset, so resending one after a lost
/// response is harmless.
fn send_with_retry(dev: &mut Device, p: &crate::protocol::Packet) -> Result<(), XferError> {
    let mut last = None;
    for _ in 0..RETRIES {
        match dev.transfer(p, Xfer::default()) {
            Ok(_) => return Ok(()),
            Err(e @ XferError::Timeout(_)) => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap())
}

fn backup(rec: &Record) {
    if let Some(dir) = crate::data_dir() {
        let path = dir.join(format!("config-{}.bin", Local::now().format("%Y%m%d-%H%M%S")));
        let _ = std::fs::write(path, rec.0);
    }
}
