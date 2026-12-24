//! Low-level CIDOO ABM066 screen protocol over Linux hidraw.
//!
//! Packet layout (all 64 bytes, report id 0x04, vendor collection 0xFF1C/0x92):
//!   byte 0     report id 0x04
//!   byte 1..2  checksum = sum(packet[3..64]) & 0xffff, little endian
//!   byte 3     command
//!   byte 4..   command payload
//!
//! Sources: ricardobeat/cidoo-abm066-tool (CIDOO_ABM066_SCREEN_PROTOCOL.md,
//! tools/cidoo-image.c) and geokkjer/abm066-lcd-clock.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const VID: u16 = 0x320F;
/// USB product id in wired mode. The 2.4 GHz dongle (0x5088) does not expose
/// the screen collection.
pub const PID_WIRED: u16 = 0x5055;
const SCREEN_DESCRIPTOR_MARK: &str = "061cff0992"; // usage page 0xFF1C, usage 0x92

pub const REPORT_ID: u8 = 0x04;
pub const REPORT_SIZE: usize = 64;
pub const PAYLOAD_OFFSET: usize = 8;
pub const MAX_PAYLOAD: usize = REPORT_SIZE - PAYLOAD_OFFSET;

pub mod cmd {
    pub const BEGIN: u8 = 0x01;
    pub const COMMIT: u8 = 0x02;
    pub const READ_CONFIG: u8 = 0x05;
    pub const WRITE_CONFIG: u8 = 0x06;
    pub const IMAGE_DATA: u8 = 0x21;
    pub const IMAGE_PREPARE: u8 = 0x23;
}

pub type Packet = [u8; REPORT_SIZE];

fn finalize(mut p: Packet) -> Packet {
    let sum: u32 = p[3..].iter().map(|&b| b as u32).sum();
    let sum = (sum & 0xFFFF) as u16;
    p[1] = sum as u8;
    p[2] = (sum >> 8) as u8;
    p
}

/// A command with no payload (begin, commit, image prepare).
pub fn simple(command: u8) -> Packet {
    let mut p = [0u8; REPORT_SIZE];
    p[0] = REPORT_ID;
    p[3] = command;
    finalize(p)
}

/// A command with a length byte, a little-endian offset of `offset_bytes`
/// bytes (2 for config, 3 for image data) and an optional payload.
pub fn with_payload(command: u8, len: u8, offset: u32, offset_bytes: usize, payload: &[u8]) -> Packet {
    assert!(payload.len() <= MAX_PAYLOAD, "payload too large");
    assert!((1..=3).contains(&offset_bytes));
    let mut p = [0u8; REPORT_SIZE];
    p[0] = REPORT_ID;
    p[3] = command;
    p[4] = len;
    for i in 0..offset_bytes {
        p[5 + i] = (offset >> (8 * i)) as u8;
    }
    p[PAYLOAD_OFFSET..PAYLOAD_OFFSET + payload.len()].copy_from_slice(payload);
    finalize(p)
}

#[derive(Debug)]
pub enum XferError {
    Timeout(u8),
    Status { command: u8, status: u8 },
    Io(io::Error),
}

impl std::fmt::Display for XferError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XferError::Timeout(c) => write!(f, "el teclado no respondió al comando 0x{c:02x}"),
            XferError::Status { command, status } => {
                write!(f, "el teclado rechazó el comando 0x{command:02x} (estado 0x{status:02x})")
            }
            XferError::Io(e) => write!(f, "error de E/S con el teclado: {e}"),
        }
    }
}

impl std::error::Error for XferError {}

impl From<io::Error> for XferError {
    fn from(e: io::Error) -> Self {
        XferError::Io(e)
    }
}

#[derive(Clone, Copy)]
pub struct Xfer {
    pub timeout: Duration,
    pub check_status: bool,
}

impl Default for Xfer {
    fn default() -> Self {
        Xfer { timeout: Duration::from_millis(1500), check_status: true }
    }
}

pub struct Device {
    file: File,
    pub path: PathBuf,
    debug: bool,
}

impl Device {
    pub fn open(path: &Path, debug: bool) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Device { file, path: path.to_owned(), debug })
    }

    /// Auto-detect the wired screen interface and open it.
    pub fn open_auto(debug: bool) -> anyhow::Result<Self> {
        let path = find_screen_interface().ok_or_else(|| {
            anyhow::anyhow!(
                "no encuentro la interfaz de pantalla (0xFF1C/0x92): conecta el teclado por cable USB con el interruptor en WIRED"
            )
        })?;
        Device::open(&path, debug).map_err(|e| anyhow::anyhow!("no puedo abrir {}: {e}", path.display()))
    }

    fn readable_within(&self, timeout: Duration) -> io::Result<bool> {
        poll_readable(&self.file, timeout)
    }

    /// Drop stale input reports so responses cannot get out of step.
    fn drain(&mut self) -> io::Result<()> {
        let mut buf = [0u8; REPORT_SIZE];
        while self.readable_within(Duration::ZERO)? {
            if self.file.read(&mut buf)? == 0 {
                break;
            }
        }
        Ok(())
    }

    /// Send one report and wait for the response that echoes `command`.
    /// Keyboard input reports and unrelated responses are skipped.
    pub fn transfer(&mut self, packet: &Packet, opts: Xfer) -> Result<Vec<u8>, XferError> {
        let command = packet[3];
        self.drain()?;
        if self.debug {
            eprintln!("  -> {}", hex(packet));
        }
        self.file.write_all(packet)?;
        let deadline = Instant::now() + opts.timeout;
        let mut buf = [0u8; REPORT_SIZE];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.readable_within(left)? {
                return Err(XferError::Timeout(command));
            }
            let n = self.file.read(&mut buf)?;
            if n == 0 {
                continue;
            }
            let mut data = buf[..n].to_vec();
            if data[0] != REPORT_ID {
                data.insert(0, REPORT_ID);
            }
            if self.debug {
                eprintln!("  <- {}", hex(&data));
            }
            if data.len() >= 4 && data[3] == command {
                if opts.check_status && data.len() >= 8 && matches!(data[7], 0xFF | 0xFE) {
                    return Err(XferError::Status { command, status: data[7] });
                }
                return Ok(data);
            }
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

/// Find `/dev/hidrawN` for the wired screen collection by scanning sysfs.
pub fn find_screen_interface() -> Option<PathBuf> {
    find_interface(&[PID_WIRED], SCREEN_DESCRIPTOR_MARK)
}

/// The hidraw node of one of our products whose report descriptor contains
/// `mark` (hex of the usage page/usage items, e.g. "0660ff0961").
pub fn find_interface(pids: &[u16], mark: &str) -> Option<PathBuf> {
    let wants: Vec<String> = pids.iter().map(|p| format!("HID_ID=0003:0000{VID:04X}:0000{p:04X}")).collect();
    let mut entries: Vec<_> = fs::read_dir("/sys/class/hidraw").ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let dev = entry.path().join("device");
        let Ok(uevent) = fs::read_to_string(dev.join("uevent")) else { continue };
        if !uevent.lines().any(|l| wants.iter().any(|w| w == l)) {
            continue;
        }
        let Ok(desc) = fs::read(dev.join("report_descriptor")) else { continue };
        if hex(&desc).replace(' ', "").contains(mark) {
            return Some(Path::new("/dev").join(entry.file_name()));
        }
    }
    None
}

/// Wait until `file` has a report to read.
pub fn poll_readable(file: &File, timeout: Duration) -> io::Result<bool> {
    let mut pfd = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
    loop {
        // SAFETY: pfd is a valid pollfd for the duration of the call.
        let r = unsafe { libc::poll(&mut pfd, 1, ms) };
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        return Ok(r > 0);
    }
}

/// True when the keyboard is plugged in through the 2.4 GHz dongle only.
pub fn dongle_present() -> bool {
    let want = format!("HID_ID=0003:0000{VID:04X}:00005088");
    fs::read_dir("/sys/class/hidraw").into_iter().flatten().flatten().any(|e| {
        fs::read_to_string(e.path().join("device/uevent")).map(|u| u.lines().any(|l| l == want)).unwrap_or(false)
    })
}

/// The Windows tool running under Wine also reads the screen interface and
/// would steal our responses, so refuse to work while it is open.
pub fn vendor_tool_running() -> Option<u32> {
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else { continue };
        if pid == std::process::id() {
            continue;
        }
        if let Ok(cmdline) = fs::read(entry.path().join("cmdline"))
            && String::from_utf8_lossy(&cmdline).contains("Image Custom Tool.exe")
        {
            return Some(pid);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_covers_bytes_3_to_63() {
        let p = simple(cmd::BEGIN);
        assert_eq!(p[0], REPORT_ID);
        assert_eq!((p[1], p[2]), (0x01, 0x00));
        let p = with_payload(cmd::IMAGE_DATA, 0x38, 0, 3, &[]);
        // matches the documented all-black first packet: 04 59 00 21 38 00 00 00
        assert_eq!(&p[..8], &[0x04, 0x59, 0x00, 0x21, 0x38, 0, 0, 0]);
    }

    #[test]
    fn checksum_wraps_at_16_bits() {
        let p = with_payload(cmd::IMAGE_DATA, 56, 0xFFFFFF, 3, &[0xFF; MAX_PAYLOAD]);
        let sum: u32 = p[3..].iter().map(|&b| b as u32).sum::<u32>() & 0xFFFF;
        assert_eq!(p[1] as u32 | (p[2] as u32) << 8, sum);
    }

    #[test]
    fn offsets_are_little_endian() {
        let p = with_payload(cmd::IMAGE_DATA, 24, 0x0A0B0C, 3, &[1, 2, 3]);
        assert_eq!(&p[4..8], &[24, 0x0C, 0x0B, 0x0A]);
        assert_eq!(&p[8..11], &[1, 2, 3]);
        let p = with_payload(cmd::READ_CONFIG, 4, 0x1234, 2, &[]);
        assert_eq!(&p[4..8], &[4, 0x34, 0x12, 0]);
    }
}
