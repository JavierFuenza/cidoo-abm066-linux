//! TUI state and actions. Device access and image processing run on worker
//! threads and report back through one channel, so the UI never blocks.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use image::imageops::{self, FilterType};
use image::DynamicImage;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::Protocol;
use ratatui_image::Resize;

use super::browser::{Browser, IMAGE_EXTENSIONS};
use super::keys::KeysState;
use super::macros::MacrosState;
use super::rgb::{RgbChange, RgbState};
use crate::keycodes::Category;
use crate::config::{self, Record};
use crate::frames::{self, Clip, Options};
use crate::protocol::{self, Device};
use crate::screen::{self, Plan};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Screen,
    Clock,
    Keys,
    Rgb,
    Macros,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Screen, Tab::Clock, Tab::Keys, Tab::Rgb, Tab::Macros];
    pub fn title(self) -> &'static str {
        match self {
            Tab::Screen => "Pantalla",
            Tab::Clock => "Reloj",
            Tab::Keys => "Teclas",
            Tab::Rgb => "RGB",
            Tab::Macros => "Macros",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    One,
    Two,
}

/// Where Custom2's content comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source2 {
    File,
    /// Same animation as Custom1 (doubles upload size).
    Same,
    /// First frame of Custom1 as a still image (cheapest).
    Still,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interval {
    /// Keep the value stored on the keyboard.
    Keep,
    /// Use the average frame delay of Custom1.
    Auto,
    Fixed(u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Confirm {
    Upload,
    SyncClock,
    RestoreKeymap,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrowserTarget {
    Image(Slot),
    KeymapBackup,
    MacroBackup,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tab(Tab),
    Pick(Slot),
    Source2(Source2),
    CycleFit,
    CycleRotate,
    ToggleDither,
    CycleInterval,
    IntervalStep(i32),
    MaxFramesStep(i32),
    ReadDevice,
    Ask(Confirm),
    ConfirmYes,
    ConfirmNo,
    CancelJob,
    BrowserEntry(usize),
    KeysRead,
    KeysLayer(usize),
    KeySelect(u8, u8),
    KeyCategory(Category),
    KeyAssign(u16),
    KeysUndo,
    KeysExport,
    KeysRestore,
    RgbRead,
    Rgb(RgbChange),
    MacrosRead,
    MacroSelect(usize),
    MacroEdit(bool),
    MacroInsert(String),
    MacroClear,
    MacroRevert,
    MacrosSave,
    MacrosExport,
    MacrosRestore,
    BrowserUp,
    BrowserClose,
    Quit,
}

#[derive(Default)]
pub struct SlotState {
    pub path: Option<PathBuf>,
    pub clip: Option<Clip>,
    pub loading: bool,
    pub error: Option<String>,
    generation: u64,
    /// Generation of the load that produced `clip`.
    clip_generation: u64,
}

/// Identifies what a cached graphics preview was built from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PreviewKey {
    gen1: u64,
    gen2: u64,
    source2: Source2,
    cols: u16,
    rows: u16,
}

struct PreviewCache {
    key: PreviewKey,
    /// None while a worker is still encoding.
    frames: Option<Vec<Protocol>>,
}

#[derive(Default)]
pub struct DeviceInfo {
    pub path: Option<PathBuf>,
    pub record: Option<Record>,
    pub error: Option<String>,
    pub read_at: Option<chrono::DateTime<Local>>,
}

pub struct Job {
    pub title: String,
    pub stage: String,
    pub progress: Option<(usize, usize, f64, Duration)>,
    pub cancel: Arc<AtomicBool>,
    pub cancellable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

pub enum Msg {
    Loaded { slot: Slot, generation: u64, result: Result<Clip, String> },
    Status(Result<(PathBuf, Record), String>),
    Clock(Result<(Record, Record), String>),
    Screen(screen::Event),
    Keymap(Result<crate::via::Keymap, String>),
    Lighting(Result<crate::via::Lighting, String>),
    Macros(Result<crate::via::MacroBuffer, String>),
    Preview { slot: Slot, key: PreviewKey, frames: Vec<Protocol> },
}

pub struct BrowserState {
    pub browser: Browser,
    pub target: BrowserTarget,
    pub visible_rows: usize,
}

pub struct App {
    pub tab: Tab,
    pub opts: Options,
    pub interval: Interval,
    pub slot1: SlotState,
    pub slot2: SlotState,
    pub source2: Source2,
    pub device: DeviceInfo,
    pub browser: Option<BrowserState>,
    pub confirm: Option<Confirm>,
    pub job: Option<Job>,
    pub log: VecDeque<(String, Level, String)>,
    pub hits: Vec<(Rect, Action)>,
    pub anim: usize,
    last_anim: Instant,
    pub quit: bool,
    pub keys: KeysState,
    pub rgb: RgbState,
    pub macros: MacrosState,
    pub(super) debug: bool,
    last_dir: PathBuf,
    /// Terminal graphics (kitty, sixel, iTerm2); None means half-blocks only.
    picker: Option<Picker>,
    previews: HashMap<Slot, PreviewCache>,
    pub(super) tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl App {
    pub fn new(debug: bool, picker: Option<Picker>) -> Self {
        let (tx, rx) = channel();
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
        let last_dir = ["Imágenes", "Pictures", "Descargas", "Downloads"]
            .iter()
            .map(|d| home.join(d))
            .find(|p| p.is_dir())
            .unwrap_or(home);
        let mut app = App {
            tab: Tab::Screen,
            opts: Options::default(),
            interval: Interval::Keep,
            slot1: SlotState::default(),
            slot2: SlotState::default(),
            source2: Source2::Still,
            device: DeviceInfo::default(),
            browser: None,
            confirm: None,
            job: None,
            log: VecDeque::new(),
            hits: vec![],
            anim: 0,
            last_anim: Instant::now(),
            quit: false,
            keys: KeysState::default(),
            rgb: RgbState::default(),
            macros: MacrosState::default(),
            debug,
            last_dir,
            picker: picker.filter(|p| p.protocol_type() != ProtocolType::Halfblocks),
            previews: HashMap::new(),
            tx,
            rx,
        };
        app.info("Conecta el teclado por cable (interruptor en WIRED). Haz clic en los botones o usa el teclado.");
        app.read_device();
        app
    }

    // ------------------------------------------------------------- logging

    fn push(&mut self, level: Level, text: impl Into<String>) {
        self.log.push_front((Local::now().format("%H:%M:%S").to_string(), level, text.into()));
        self.log.truncate(200);
    }
    pub(super) fn info(&mut self, t: impl Into<String>) {
        self.push(Level::Info, t)
    }
    pub(super) fn ok(&mut self, t: impl Into<String>) {
        self.push(Level::Ok, t)
    }
    pub(super) fn warn(&mut self, t: impl Into<String>) {
        self.push(Level::Warn, t)
    }
    pub(super) fn error(&mut self, t: impl Into<String>) {
        self.push(Level::Error, t)
    }

    // ------------------------------------------------------------ derived

    pub fn clip2(&self) -> Option<Clip> {
        let c1 = self.slot1.clip.as_ref();
        match self.source2 {
            Source2::File => self.slot2.clip.clone(),
            Source2::Same => c1.cloned(),
            Source2::Still => c1.map(Clip::still),
        }
    }

    pub fn effective_interval(&self) -> Option<u16> {
        match self.interval {
            Interval::Keep => None,
            Interval::Auto => self.slot1.clip.as_ref().map(|c| c.delay_ms.clamp(20, 1000) as u16),
            Interval::Fixed(ms) => Some(ms),
        }
    }

    /// Interval the preview animates with.
    pub fn preview_interval(&self) -> u32 {
        self.effective_interval()
            .map(|v| v as u32)
            .or(self.device.record.map(|r| r.interval_ms() as u32))
            .unwrap_or(100)
            .max(20)
    }

    pub fn uses_kitty(&self) -> bool {
        self.picker.as_ref().is_some_and(|p| p.protocol_type() == ProtocolType::Kitty)
    }

    /// Graphics-protocol frames for a slot's preview in `area`, if ready.
    /// Starts encoding them on a worker thread when missing or stale.
    pub fn graphic_preview(&mut self, slot: Slot, area: Rect) -> Option<&[Protocol]> {
        let picker = self.picker.clone()?;
        let clip = match slot {
            Slot::One => self.slot1.clip.clone(),
            Slot::Two => self.clip2(),
        }?;
        let key = PreviewKey {
            gen1: self.slot1.clip_generation,
            gen2: if slot == Slot::Two { self.slot2.clip_generation } else { 0 },
            source2: if slot == Slot::Two { self.source2 } else { Source2::File },
            cols: area.width,
            rows: area.height,
        };
        if self.previews.get(&slot).map(|c| c.key) != Some(key) {
            self.previews.insert(slot, PreviewCache { key, frames: None });
            let tx = self.tx.clone();
            thread::spawn(move || {
                let frames = encode_preview(&picker, &clip.frames, key.cols, key.rows);
                let _ = tx.send(Msg::Preview { slot, key, frames });
            });
        }
        self.previews.get(&slot)?.frames.as_deref()
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn tick(&mut self) {
        let step = Duration::from_millis(self.preview_interval() as u64);
        if self.last_anim.elapsed() >= step {
            self.anim = self.anim.wrapping_add(1);
            self.last_anim = Instant::now();
        }
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg);
        }
    }

    // ------------------------------------------------------------ actions

    pub fn act(&mut self, action: Action) {
        match action {
            Action::Tab(t) => {
                self.tab = t;
                if t == Tab::Keys && self.keys.keymap.is_none() && self.keys.error.is_none() {
                    self.keys_read();
                }
                if t == Tab::Rgb && self.rgb.lighting.is_none() && self.rgb.error.is_none() {
                    self.rgb_read();
                }
                if t == Tab::Macros && !self.macros.loaded() && self.macros.error.is_none() {
                    self.macros_read();
                }
                if t != Tab::Macros {
                    self.macros.editing = false;
                }
            }
            Action::KeysRead => self.keys_read(),
            Action::RgbRead => self.rgb_read(),
            Action::Rgb(c) => self.rgb_change(c),
            Action::MacrosRead => {
                if self.macros.any_dirty() {
                    self.info("Se descartaron los cambios sin guardar.");
                }
                self.macros_read();
            }
            Action::MacroSelect(i) => self.macros.select(i),
            Action::MacroEdit(on) => {
                self.macros.editing = on && self.macros.loaded();
                if self.macros.editing {
                    self.macros.cursor_end();
                }
            }
            Action::MacroInsert(t) => {
                if self.macros.loaded() {
                    self.macros.insert(&t);
                    self.macros.editing = true;
                }
            }
            Action::MacroClear => {
                let i = self.macros.selected;
                if let Some(d) = self.macros.drafts.get_mut(i) {
                    d.clear();
                    self.macros.cursor = 0;
                }
            }
            Action::MacroRevert => {
                let i = self.macros.selected;
                if let (Some(d), Some(s)) = (self.macros.drafts.get_mut(i), self.macros.saved.get(i)) {
                    *d = s.clone();
                    self.macros.cursor_end();
                }
            }
            Action::MacrosSave => self.macros_save(),
            Action::MacrosExport => self.macros_export(),
            Action::MacrosRestore => {
                if !self.macros.loaded() {
                    self.warn("Primero lee las macros del teclado.");
                } else {
                    self.macros.editing = false;
                    let dir = crate::data_dir().unwrap_or_else(|| self.last_dir.clone());
                    self.browser = Some(BrowserState {
                        browser: Browser::new(&dir, &["json"]),
                        target: BrowserTarget::MacroBackup,
                        visible_rows: 10,
                    });
                }
            }
            Action::KeysLayer(l) => self.keys.layer = l,
            Action::KeySelect(r, c) => self.keys.selected = Some((r, c)),
            Action::KeyCategory(c) => {
                self.keys.category = c;
                self.keys.palette_scroll = 0;
            }
            Action::KeyAssign(code) => self.keys_assign(code),
            Action::KeysUndo => self.keys_undo(),
            Action::KeysExport => self.keys_export(),
            Action::KeysRestore => {
                if self.keys.keymap.is_none() {
                    self.warn("Primero lee el mapa de teclas.");
                } else {
                    let dir = crate::data_dir().unwrap_or_else(|| self.last_dir.clone());
                    self.browser = Some(BrowserState {
                        browser: Browser::new(&dir, &["json"]),
                        target: BrowserTarget::KeymapBackup,
                        visible_rows: 10,
                    });
                }
            }
            Action::Quit => {
                if self.job.as_ref().is_some_and(|j| j.cancellable) {
                    self.warn("Hay una subida en curso: cancélala antes de salir.");
                    return;
                }
                if self.macros.any_dirty() && !self.macros.quit_warned {
                    self.macros.quit_warned = true;
                    self.warn("Hay macros sin guardar: pulsa «s» para guardarlas o «q» otra vez para salir sin guardar.");
                    return;
                }
                self.quit = true;
            }
            Action::Pick(slot) => {
                self.browser = Some(BrowserState {
                    browser: Browser::new(&self.last_dir, IMAGE_EXTENSIONS),
                    target: BrowserTarget::Image(slot),
                    visible_rows: 10,
                });
            }
            Action::BrowserEntry(i) => {
                let chosen = self.browser.as_mut().and_then(|b| b.browser.activate(i));
                if let Some(path) = chosen {
                    let target = self.browser.take().map(|b| b.target);
                    let target = match target {
                        Some(BrowserTarget::Image(s)) => s,
                        Some(BrowserTarget::KeymapBackup) => {
                            self.keys_restore_file(&path);
                            return;
                        }
                        Some(BrowserTarget::MacroBackup) => {
                            self.macros_restore_file(&path);
                            return;
                        }
                        None => return,
                    };
                    if let Some(dir) = path.parent() {
                        self.last_dir = dir.to_owned();
                    }
                    if target == Slot::Two {
                        self.source2 = Source2::File;
                    }
                    self.slot_mut(target).path = Some(path);
                    self.reload(target);
                }
            }
            Action::BrowserUp => {
                if let Some(b) = self.browser.as_mut() {
                    b.browser.up();
                }
            }
            Action::BrowserClose => self.browser = None,
            Action::Source2(s) => {
                self.source2 = s;
                if s == Source2::File && self.slot2.path.is_none() {
                    self.act(Action::Pick(Slot::Two));
                }
            }
            Action::CycleFit => {
                self.opts.fit = self.opts.fit.next();
                self.reload_all();
            }
            Action::CycleRotate => {
                self.opts.rotate = (self.opts.rotate + 90) % 360;
                self.reload_all();
            }
            Action::ToggleDither => {
                self.opts.dither = !self.opts.dither;
                self.reload_all();
            }
            Action::CycleInterval => {
                self.interval = match self.interval {
                    Interval::Keep => Interval::Auto,
                    Interval::Auto => Interval::Fixed(self.preview_interval() as u16),
                    Interval::Fixed(_) => Interval::Keep,
                }
            }
            Action::IntervalStep(d) => {
                let base = self.preview_interval() as i32;
                self.interval = Interval::Fixed((base + d).clamp(20, 1000) as u16);
            }
            Action::MaxFramesStep(d) => {
                self.opts.max_frames = (self.opts.max_frames as i32 + d).clamp(1, 100) as usize;
                self.reload_all();
            }
            Action::ReadDevice => self.read_device(),
            Action::Ask(c) => self.ask(c),
            Action::ConfirmYes => {
                if let Some(c) = self.confirm.take() {
                    match c {
                        Confirm::Upload => self.start_upload(),
                        Confirm::SyncClock => self.start_sync_clock(),
                        Confirm::RestoreKeymap => self.keys_restore_apply(),
                    }
                }
            }
            Action::ConfirmNo => {
                self.confirm = None;
                self.keys.pending_restore = None;
            }
            Action::CancelJob => {
                if let Some(job) = &self.job {
                    job.cancel.store(true, Ordering::Relaxed);
                    self.warn("Cancelando después del trozo actual…");
                }
            }
        }
    }

    /// Load a file into Custom1 at start-up (from the command line).
    pub fn preload(&mut self, path: PathBuf) {
        if let Some(dir) = path.parent().filter(|d| d.is_dir()) {
            self.last_dir = dir.to_owned();
        }
        self.slot1.path = Some(path);
        self.reload(Slot::One);
    }

    fn slot_mut(&mut self, s: Slot) -> &mut SlotState {
        match s {
            Slot::One => &mut self.slot1,
            Slot::Two => &mut self.slot2,
        }
    }

    fn reload_all(&mut self) {
        self.reload(Slot::One);
        self.reload(Slot::Two);
    }

    fn reload(&mut self, slot: Slot) {
        let opts = self.opts;
        let tx = self.tx.clone();
        let st = self.slot_mut(slot);
        let Some(path) = st.path.clone() else { return };
        st.generation += 1;
        st.loading = true;
        st.error = None;
        let generation = st.generation;
        thread::spawn(move || {
            let result = frames::load(&path, opts).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Loaded { slot, generation, result });
        });
    }

    fn device_guard(&mut self) -> bool {
        if self.busy() {
            self.warn("Espera a que termine la operación actual.");
            return false;
        }
        if let Some(pid) = protocol::vendor_tool_running() {
            self.error(format!(
                "El programa de Windows (Image Custom Tool, pid {pid}) está abierto y usa la misma interfaz. Ciérralo primero."
            ));
            return false;
        }
        true
    }

    fn read_device(&mut self) {
        if !self.device_guard() {
            return;
        }
        let tx = self.tx.clone();
        let debug = self.debug;
        self.job = Some(Job {
            title: "Leyendo el teclado".into(),
            stage: "Leyendo la configuración…".into(),
            progress: None,
            cancel: Arc::new(AtomicBool::new(false)),
            cancellable: false,
        });
        thread::spawn(move || {
            let r = (|| {
                let mut dev = Device::open_auto(debug)?;
                let rec = config::read(&mut dev)?;
                Ok::<_, anyhow::Error>((dev.path.clone(), rec))
            })();
            let _ = tx.send(Msg::Status(r.map_err(|e| format!("{e:#}"))));
        });
    }

    fn ask(&mut self, c: Confirm) {
        if !self.device_guard() {
            return;
        }
        if c == Confirm::Upload
            && let Err(e) = self.plan()
        {
            self.error(e);
            return;
        }
        self.confirm = Some(c);
    }

    pub fn plan(&self) -> Result<Plan, String> {
        if self.slot1.loading || self.slot2.loading {
            return Err("Espera a que terminen de cargar las imágenes.".into());
        }
        let custom1 = self.slot1.clip.clone().ok_or("Elige primero una imagen o GIF para Custom1.")?;
        let custom2 = self.clip2().ok_or("Elige una imagen para Custom2, o usa «igual» o «quieta».")?;
        let plan = Plan { custom1, custom2, interval_ms: self.effective_interval() };
        if plan.total_frames() > screen::MAX_TOTAL_FRAMES {
            return Err(format!(
                "{} cuadros en total superan el límite de {}. Baja «máx. cuadros».",
                plan.total_frames(),
                screen::MAX_TOTAL_FRAMES
            ));
        }
        Ok(plan)
    }

    fn start_upload(&mut self) {
        let plan = match self.plan() {
            Ok(p) => p,
            Err(e) => return self.error(e),
        };
        if !self.device_guard() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            title: "Subiendo a la pantalla".into(),
            stage: "Abriendo el teclado…".into(),
            progress: None,
            cancel: cancel.clone(),
            cancellable: true,
        });
        let total = plan.total_frames();
        self.info(format!("Subiendo {total} cuadros ({} paquetes)…", plan.packets()));
        let tx = self.tx.clone();
        let debug = self.debug;
        thread::spawn(move || {
            let (etx, erx) = channel();
            let worker = thread::spawn(move || match Device::open_auto(debug) {
                Ok(dev) => screen::upload(dev, plan, cancel, etx),
                Err(e) => {
                    let _ = etx.send(screen::Event::Failed { error: format!("{e:#}"), image_store_touched: false });
                }
            });
            for ev in erx {
                if tx.send(Msg::Screen(ev)).is_err() {
                    break;
                }
            }
            let _ = worker.join();
        });
    }

    fn start_sync_clock(&mut self) {
        if !self.device_guard() {
            return;
        }
        self.job = Some(Job {
            title: "Sincronizando la hora".into(),
            stage: "Escribiendo la hora del PC…".into(),
            progress: None,
            cancel: Arc::new(AtomicBool::new(false)),
            cancellable: false,
        });
        let tx = self.tx.clone();
        let debug = self.debug;
        thread::spawn(move || {
            let r = Device::open_auto(debug).and_then(|mut d| config::sync_clock(&mut d));
            let _ = tx.send(Msg::Clock(r.map_err(|e| format!("{e:#}"))));
        });
    }

    // ----------------------------------------------------------- messages

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Loaded { slot, generation, result } => {
                let st = self.slot_mut(slot);
                if st.generation != generation {
                    return; // superseded by a newer load
                }
                st.loading = false;
                match result {
                    Ok(clip) => {
                        st.clip_generation = generation;
                        let name = st.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                        let text = if clip.source_frames > clip.frames.len() {
                            format!("{}: {} de {} cuadros (muestreados), {} ms", name.unwrap_or_default(), clip.frames.len(), clip.source_frames, clip.delay_ms)
                        } else {
                            format!("{}: {} cuadro(s), {} ms", name.unwrap_or_default(), clip.frames.len(), clip.delay_ms)
                        };
                        st.clip = Some(clip);
                        self.info(text);
                    }
                    Err(e) => {
                        st.clip = None;
                        st.error = Some(e.clone());
                        self.error(e);
                    }
                }
            }
            Msg::Status(r) => {
                self.job = None;
                self.device.read_at = Some(Local::now());
                match r {
                    Ok((path, rec)) => {
                        self.device = DeviceInfo { path: Some(path), record: Some(rec), error: None, read_at: Some(Local::now()) };
                        self.ok(format!("Teclado leído: {rec}"));
                    }
                    Err(e) => {
                        let hint = if protocol::dongle_present() && protocol::find_screen_interface().is_none() {
                            " (está conectado por el dongle 2.4 GHz; la pantalla solo se configura por cable)"
                        } else {
                            ""
                        };
                        self.device.error = Some(format!("{e}{hint}"));
                        self.device.record = None;
                        self.warn(format!("{e}{hint}"));
                    }
                }
            }
            Msg::Clock(r) => {
                self.job = None;
                match r {
                    Ok((_, new)) => {
                        self.device.record = Some(new);
                        self.device.read_at = Some(Local::now());
                        self.ok("Hora sincronizada con el PC.");
                    }
                    Err(e) => self.error(e),
                }
            }
            Msg::Screen(ev) => self.handle_screen(ev),
            Msg::Keymap(r) => self.keys_loaded(r),
            Msg::Lighting(r) => self.rgb_loaded(r),
            Msg::Macros(r) => self.macros_loaded(r),
            Msg::Preview { slot, key, frames } => {
                if let Some(c) = self.previews.get_mut(&slot)
                    && c.key == key
                {
                    c.frames = Some(frames);
                }
            }
        }
    }

    fn handle_screen(&mut self, ev: screen::Event) {
        match ev {
            screen::Event::Stage(s) => {
                if let Some(j) = self.job.as_mut() {
                    j.stage = s;
                }
            }
            screen::Event::Progress { sent, total, rate_kib, eta } => {
                if let Some(j) = self.job.as_mut() {
                    j.stage = "Enviando imágenes…".into();
                    j.progress = Some((sent, total, rate_kib, eta));
                }
            }
            screen::Event::Done(rec) => {
                self.job = None;
                self.device.record = Some(rec);
                self.device.read_at = Some(Local::now());
                self.ok("¡Listo! Usa Fn+Enter en el teclado para ver Custom1 y Custom2.");
            }
            screen::Event::Cancelled => {
                self.job = None;
                self.warn("Subida cancelada. Si alcanzó a empezar a enviar imágenes, la pantalla puede verse incompleta: vuelve a subir para arreglarla.");
            }
            screen::Event::Failed { error, image_store_touched } => {
                self.job = None;
                self.error(error);
                if image_store_touched {
                    self.warn("Las imágenes quedaron a medias. Vuelve a subir (con el cable bien conectado) para arreglarlo.");
                } else {
                    self.info("No se alcanzó a tocar la memoria de imágenes.");
                }
            }
        }
    }
}

/// Scale LCD frames to fit `cols` x `rows` cells: whole-number nearest
/// scaling keeps each LCD pixel a crisp square; smaller areas get a smooth
/// downscale. Then encode them for the terminal's graphics protocol.
fn encode_preview(picker: &Picker, frames: &[image::RgbImage], cols: u16, rows: u16) -> Vec<Protocol> {
    let fs = picker.font_size();
    let (pw, ph) = (cols as u32 * fs.width as u32, rows as u32 * fs.height as u32);
    let (w, h) = (frames::LCD_W, frames::LCD_H);
    let k = (pw as f32 / w as f32).min(ph as f32 / h as f32);
    // close to a whole number: crisp square pixels; otherwise fill the
    // space with a smooth filter instead of leaving a small image
    let (k, filter) = if k >= 1.0 && k - k.floor() < 0.2 {
        (k.floor(), FilterType::Nearest)
    } else if k >= 1.0 {
        (k, FilterType::CatmullRom)
    } else {
        (k, FilterType::Triangle)
    };
    let (nw, nh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
    frames
        .iter()
        .filter_map(|f| {
            let img = imageops::resize(f, nw, nh, filter);
            picker.new_protocol(DynamicImage::ImageRgb8(img), Size::new(cols, rows), Resize::Fit(None)).ok()
        })
        .collect()
}
