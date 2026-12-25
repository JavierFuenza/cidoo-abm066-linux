//! Drawing. Every clickable widget registers its area in `app.hits`; when a
//! modal is open only the modal's areas are registered.

use chrono::Local;
use image::imageops::{self, FilterType};
use image::RgbImage;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Gauge, Paragraph, Widget, Wrap};
use ratatui::Frame;

use super::app::{Action, App, BrowserTarget, Confirm, Interval, Level, Slot, Source2, Tab};
use crate::keycodes::{self, Category};
use crate::frames::{LCD_H, LCD_W};

const ACCENT: Color = Color::Rgb(232, 160, 150);
const DIM: Color = Color::Rgb(130, 120, 125);
const BUTTON_BG: Color = Color::Rgb(60, 45, 50);
const PRIMARY_BG: Color = Color::Rgb(150, 70, 70);

pub fn draw(f: &mut Frame, app: &mut App) {
    app.hits.clear();
    let [tabs, body, log] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(10), Constraint::Length(6)]).areas(f.area());
    draw_tabs(f, app, tabs);
    match app.tab {
        Tab::Screen => draw_screen(f, app, body),
        Tab::Clock => draw_clock(f, app, body),
        Tab::Keys => draw_keys(f, app, body),
        Tab::Rgb => draw_rgb(f, app, body),
        Tab::Macros => draw_macros(f, app, body),
    }
    draw_log(f, app, log);

    // modals: only their buttons stay clickable
    if app.browser.is_some() {
        app.hits.clear();
        draw_browser(f, app);
    } else if app.job.is_some() {
        app.hits.clear();
        draw_job(f, app);
    } else if let Some(c) = app.confirm {
        app.hits.clear();
        draw_confirm(f, app, c);
    }
}

// ---------------------------------------------------------------- widgets

fn button(f: &mut Frame, app: &mut App, area: Rect, label: &str, action: Action, primary: bool) -> Rect {
    let text = format!(" {label} ");
    let w = (text.chars().count() as u16).min(area.width);
    let r = Rect { width: w, height: 1.min(area.height), ..area };
    let style = if primary {
        Style::new().bg(PRIMARY_BG).fg(Color::White).add_modifier(Modifier::BOLD)
    } else {
        Style::new().bg(BUTTON_BG).fg(Color::White)
    };
    f.render_widget(Paragraph::new(text).style(style), r);
    app.hits.push((r, action));
    r
}

/// Lay out buttons left to right on one row, one space apart.
fn button_row(f: &mut Frame, app: &mut App, area: Rect, items: Vec<(String, Action, bool)>) {
    let mut x = area.x;
    for (label, action, primary) in items {
        if x >= area.right() {
            break;
        }
        let r = Rect { x, y: area.y, width: area.right() - x, height: 1 };
        let used = button(f, app, r, &label, action, primary);
        x += used.width + 1;
    }
}

fn panel(title: &str) -> Block<'static> {
    Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(DIM)).title(Span::styled(
        format!(" {title} "),
        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
    ))
}

fn radio(selected: bool, label: &str) -> String {
    format!("{} {label}", if selected { "◉" } else { "○" })
}

/// Truecolor preview using upper-half blocks: two pixels per cell.
struct Preview<'a>(&'a RgbImage);

impl Widget for Preview<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let img = self.0;
        if area.width == 0 || area.height == 0 {
            return;
        }
        // largest integer-ish scale that fits, keeping square pixels
        let scale = (area.width as f32 / LCD_W as f32).min((area.height as f32 * 2.0) / LCD_H as f32);
        let w = ((LCD_W as f32 * scale) as u16).max(1);
        let h = (((LCD_H as f32 * scale) / 2.0) as u16).max(1);
        let ox = area.x + (area.width - w) / 2;
        let oy = area.y + (area.height - h) / 2;
        // average when shrinking (skipping pixels looks jagged), crisp when enlarging
        let filter = if scale < 1.0 { FilterType::Triangle } else { FilterType::Nearest };
        let small = imageops::resize(img, w as u32, h as u32 * 2, filter);
        let sample = |px: u16, py: u16| {
            let p = small.get_pixel(px as u32, py as u32).0;
            Color::Rgb(p[0], p[1], p[2])
        };
        for cy in 0..h {
            for cx in 0..w {
                if let Some(cell) = buf.cell_mut((ox + cx, oy + cy)) {
                    cell.set_symbol("▀").set_fg(sample(cx, cy * 2)).set_bg(sample(cx, cy * 2 + 1));
                }
            }
        }
    }
}

// ------------------------------------------------------------------- tabs

fn draw_tabs(f: &mut Frame, app: &mut App, area: Rect) {
    let mut x = area.x + 1;
    f.render_widget(Paragraph::new("").style(Style::new().bg(Color::Rgb(35, 28, 32))), area);
    for t in Tab::ALL {
        let label = format!(" {} ", t.title());
        let w = label.chars().count() as u16;
        let r = Rect { x, y: area.y, width: w.min(area.right().saturating_sub(x)), height: 1 };
        let style = if app.tab == t {
            Style::new().bg(ACCENT).fg(Color::Black).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::White).bg(Color::Rgb(35, 28, 32))
        };
        f.render_widget(Paragraph::new(label).style(style), r);
        app.hits.push((r, Action::Tab(t)));
        x += w + 1;
    }
    let title = " CIDOO ABM066 ";
    let tw = title.len() as u16;
    if area.width > x + tw {
        let r = Rect { x: area.right() - tw - 1, width: tw, ..area };
        f.render_widget(Paragraph::new(title).style(Style::new().fg(DIM).bg(Color::Rgb(35, 28, 32))), r);
    }
    let qr = Rect { x: area.right().saturating_sub(tw + 9), width: 7, ..area };
    if qr.x > x {
        button(f, app, qr, "Salir", Action::Quit, false);
    }
}

// ----------------------------------------------------------------- screen

fn draw_screen(f: &mut Frame, app: &mut App, area: Rect) {
    let [main, device] = Layout::vertical([Constraint::Min(8), Constraint::Length(4)]).areas(area);
    let [c1, c2, opts] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(30), Constraint::Percentage(40)])
            .areas(main);
    draw_slot(f, app, c1, Slot::One);
    draw_slot(f, app, c2, Slot::Two);
    draw_options(f, app, opts);
    draw_device(f, app, device);
}

fn draw_slot(f: &mut Frame, app: &mut App, area: Rect, slot: Slot) {
    let title = if slot == Slot::One { "Custom1" } else { "Custom2" };
    let block = panel(title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [preview, info, controls] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(2), Constraint::Length(if slot == Slot::Two { 2 } else { 1 })])
            .areas(inner);

    let (clip, st) = match slot {
        Slot::One => (app.slot1.clip.clone(), &app.slot1),
        Slot::Two => (app.clip2(), &app.slot2),
    };
    let loading = match (slot, app.source2) {
        (Slot::Two, Source2::Same | Source2::Still) => app.slot1.loading,
        _ => st.loading,
    };
    let error = st.error.clone();
    let file_name =
        st.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(clip) = &clip {
        let anim = app.anim;
        if let Some(frames) = app.graphic_preview(slot, preview).filter(|v| !v.is_empty()) {
            let p = &frames[anim % frames.len()];
            let s = p.size();
            let r = Rect {
                x: preview.x + preview.width.saturating_sub(s.width) / 2,
                y: preview.y + preview.height.saturating_sub(s.height) / 2,
                width: s.width.min(preview.width),
                height: s.height.min(preview.height),
            };
            f.render_widget(ratatui_image::Image::new(p), r);
        } else {
            f.render_widget(Preview(&clip.frames[anim % clip.frames.len()]), preview);
        }
    } else {
        let msg = if loading {
            "Cargando…".to_string()
        } else if let Some(e) = &error {
            format!("⚠ {e}")
        } else {
            "Sin imagen".to_string()
        };
        f.render_widget(
            Paragraph::new(msg).alignment(Alignment::Center).wrap(Wrap { trim: true }).fg(DIM),
            preview.inner(ratatui::layout::Margin::new(1, preview.height / 3)),
        );
    }

    let name = match (slot, app.source2) {
        (Slot::Two, Source2::Same) => "igual que Custom1".to_string(),
        (Slot::Two, Source2::Still) => "primer cuadro de Custom1".to_string(),
        _ => file_name,
    };
    let frames = clip.as_ref().map(|c| format!("{} cuadro(s)", c.frames.len())).unwrap_or_default();
    f.render_widget(
        Paragraph::new(vec![Line::from(name).fg(Color::White), Line::from(frames).fg(DIM)]).alignment(Alignment::Center),
        info,
    );

    match slot {
        Slot::One => button_row(f, app, controls, vec![("Elegir archivo…".into(), Action::Pick(Slot::One), false)]),
        Slot::Two => {
            let [a, b] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(controls);
            let s = app.source2;
            button_row(
                f,
                app,
                a,
                vec![
                    (radio(s == Source2::Still, "quieta"), Action::Source2(Source2::Still), false),
                    (radio(s == Source2::Same, "igual"), Action::Source2(Source2::Same), false),
                    (radio(s == Source2::File, "otra"), Action::Source2(Source2::File), false),
                ],
            );
            button_row(f, app, b, vec![("Elegir archivo…".into(), Action::Pick(Slot::Two), false)]);
        }
    }
}

fn draw_options(f: &mut Frame, app: &mut App, area: Rect) {
    let block = panel("Opciones");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let rows = Layout::vertical([Constraint::Length(1); 12]).split(inner);
    let label_w = 14u16;
    let row = |i: usize| {
        let r = rows[i];
        (Rect { width: label_w.min(r.width), ..r }, Rect { x: r.x + label_w, width: r.width.saturating_sub(label_w), ..r })
    };
    let lbl = |f: &mut Frame, r: Rect, t: &str| f.render_widget(Paragraph::new(t.to_string()).fg(DIM), r);

    let (l, v) = row(0);
    lbl(f, l, "Ajuste");
    button_row(f, app, v, vec![(app.opts.fit.name().into(), Action::CycleFit, false)]);

    let (l, v) = row(1);
    lbl(f, l, "Rotación");
    button_row(f, app, v, vec![(format!("{}°", app.opts.rotate), Action::CycleRotate, false)]);

    let (l, v) = row(2);
    lbl(f, l, "Tramado");
    let d = if app.opts.dither { "sí" } else { "no" };
    button_row(f, app, v, vec![(d.into(), Action::ToggleDither, false)]);

    let (l, v) = row(3);
    lbl(f, l, "Velocidad");
    let mode = match app.interval {
        Interval::Keep => format!("{} ms teclado", app.device.record.map(|r| r.interval_ms()).unwrap_or(0)),
        Interval::Auto => format!("{} ms GIF", app.effective_interval().unwrap_or(0)),
        Interval::Fixed(ms) => format!("{ms} ms"),
    };
    button_row(
        f,
        app,
        v,
        vec![
            ("−".into(), Action::IntervalStep(-10), false),
            (mode, Action::CycleInterval, false),
            ("+".into(), Action::IntervalStep(10), false),
        ],
    );

    let (l, v) = row(4);
    lbl(f, l, "Máx. cuadros");
    button_row(
        f,
        app,
        v,
        vec![
            ("−".into(), Action::MaxFramesStep(-10), false),
            (format!("{}", app.opts.max_frames), Action::MaxFramesStep(0), false),
            ("+".into(), Action::MaxFramesStep(10), false),
        ],
    );

    let summary = match app.plan() {
        Ok(p) => {
            let secs = p.packets() as f64 * 0.004; // ~4 ms per round trip
            vec![
                Line::from(format!(
                    "{} cuadros · {} KiB · {} paquetes",
                    p.total_frames(),
                    p.payload_len() / 1024,
                    p.packets()
                )),
                Line::from(format!("tiempo estimado ≈ {}", fmt_duration(secs as u64))).fg(DIM),
            ]
        }
        Err(e) => vec![Line::from(e).fg(DIM)],
    };
    let sr = Rect { height: 2, ..rows[6] };
    f.render_widget(Paragraph::new(summary).wrap(Wrap { trim: true }), sr);

    button_row(f, app, rows[9], vec![("⬆ Subir al teclado".into(), Action::Ask(Confirm::Upload), true)]);
    f.render_widget(
        Paragraph::new("Reemplaza Custom1 y Custom2. Lo de fábrica no se puede recuperar.").fg(DIM).wrap(Wrap { trim: true }),
        Rect { height: 2, ..rows[10] },
    );
}

fn draw_device(f: &mut Frame, app: &mut App, area: Rect) {
    let block = panel("Teclado");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [text, btn] = Layout::horizontal([Constraint::Min(10), Constraint::Length(14)]).areas(inner);
    let lines = match (&app.device.record, &app.device.error) {
        (Some(r), _) => vec![
            Line::from(vec![
                Span::styled("● ", Style::new().fg(Color::Green)),
                Span::raw(app.device.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
            ]),
            Line::from(r.to_string()).fg(DIM),
        ],
        (None, Some(e)) => vec![Line::from(vec![Span::styled("● ", Style::new().fg(Color::Red)), Span::raw(e.clone())])],
        (None, None) => vec![Line::from("Sin leer").fg(DIM)],
    };
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), text);
    button_row(f, app, btn, vec![("↻ Leer".into(), Action::ReadDevice, false)]);
}

// ------------------------------------------------------------------ clock

fn draw_clock(f: &mut Frame, app: &mut App, area: Rect) {
    let block = panel("Reloj de la pantalla");
    let inner = block.inner(area).inner(ratatui::layout::Margin::new(2, 1));
    f.render_widget(block, area);
    let now = Local::now();
    let kb = app.device.record.and_then(|r| r.clock());
    let mut lines = vec![
        Line::from(vec![Span::styled("Hora del PC         ", Style::new().fg(DIM)), Span::raw(now.format("%Y-%m-%d %H:%M:%S").to_string()).bold()]),
        Line::from(vec![
            Span::styled("Última hora escrita ", Style::new().fg(DIM)),
            Span::raw(kb.map(|c| c.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_else(|| "—".into())).bold(),
        ]),
        Line::from(""),
        Line::from("El teclado guarda la hora en que se escribió por última vez y su reloj interno avanza desde ahí;").fg(DIM),
        Line::from("con el tiempo se atrasa o adelanta. Sincronizar escribe solo los 7 bytes de la hora.").fg(DIM),
        Line::from("Subir imágenes también sincroniza la hora.").fg(DIM),
    ];
    if let Some(r) = app.device.read_at {
        lines.push(Line::from(format!("Leído a las {}", r.format("%H:%M:%S"))).fg(DIM));
    }
    let [text, btns] = Layout::vertical([Constraint::Length(8), Constraint::Length(1)]).areas(inner);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), text);
    button_row(
        f,
        app,
        btns,
        vec![
            ("⟳ Sincronizar con el PC".into(), Action::Ask(Confirm::SyncClock), true),
            ("↻ Leer".into(), Action::ReadDevice, false),
        ],
    );
}

fn draw_log(f: &mut Frame, app: &App, area: Rect) {
    let block = panel("Registro");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let lines: Vec<Line> = app
        .log
        .iter()
        .take(inner.height as usize)
        .map(|(t, lvl, msg)| {
            let (mark, color) = match lvl {
                Level::Info => ("·", Color::White),
                Level::Ok => ("✓", Color::Green),
                Level::Warn => ("!", Color::Yellow),
                Level::Error => ("✗", Color::Red),
            };
            Line::from(vec![
                Span::styled(format!("{t} "), Style::new().fg(DIM)),
                Span::styled(format!("{mark} "), Style::new().fg(color)),
                Span::styled(msg.clone(), Style::new().fg(color)),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

// ------------------------------------------------------------------- keys

/// Lay buttons out left to right, wrapping onto the next rows of `area`.
/// Returns how many items did not fit.
fn button_flow(f: &mut Frame, app: &mut App, area: Rect, items: Vec<(String, Action, bool)>) -> usize {
    let (mut x, mut y) = (area.x, area.y);
    for (i, (label, action, primary)) in items.iter().enumerate() {
        let w = label.chars().count() as u16 + 2;
        if x + w > area.right() && x > area.x {
            x = area.x;
            y += 1;
        }
        if y >= area.bottom() {
            return items.len() - i;
        }
        let r = Rect { x, y, width: area.right() - x, height: 1 };
        let used = button(f, app, r, label, action.clone(), *primary);
        x += used.width + 1;
    }
    0
}

fn key_style(code: u16, selected: bool) -> Style {
    if selected {
        return Style::new().bg(ACCENT).fg(Color::Black).add_modifier(Modifier::BOLD);
    }
    match code {
        keycodes::KC_TRNS => Style::new().bg(Color::Rgb(40, 34, 38)).fg(DIM),
        keycodes::KC_NO => Style::new().bg(Color::Rgb(30, 25, 28)).fg(Color::Rgb(90, 80, 85)),
        0x4000..=0x5fff if (keycodes::QK_KB..=0x5f8f).contains(&code) => {
            Style::new().bg(Color::Rgb(45, 75, 60)).fg(Color::White)
        }
        keycodes::QK_MACRO..=0x5f21 => Style::new().bg(Color::Rgb(85, 55, 105)).fg(Color::White),
        0x4000..=0x5bff | 0x5f10 | 0x5f11 => Style::new().bg(Color::Rgb(50, 60, 100)).fg(Color::White),
        0x00e0..=0x00e7 => Style::new().bg(Color::Rgb(80, 60, 70)).fg(Color::White),
        _ => Style::new().bg(BUTTON_BG).fg(Color::White),
    }
}

fn draw_keys(f: &mut Frame, app: &mut App, area: Rect) {
    let [toolbar, board, info, palette] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(8), Constraint::Length(3), Constraint::Length(7)])
            .areas(area);

    // toolbar: layers + actions
    let layers = app.keys.keymap.as_ref().map(|k| k.layers.len()).unwrap_or(0);
    let mut items: Vec<(String, Action, bool)> =
        (0..layers).map(|l| (format!("Capa {l}"), Action::KeysLayer(l), l == app.keys.layer)).collect();
    items.push(("↻ Leer".into(), Action::KeysRead, false));
    if layers > 0 {
        items.push(("⤓ Exportar".into(), Action::KeysExport, false));
        items.push(("⤒ Restaurar…".into(), Action::KeysRestore, false));
    }
    if app.keys.can_undo() {
        items.push(("↶ Deshacer (z)".into(), Action::KeysUndo, false));
    }
    button_row(f, app, Rect { x: toolbar.x + 1, width: toolbar.width.saturating_sub(1), ..toolbar }, items);

    let block = panel(&app.keys.layout.name.clone());
    let inner = block.inner(board);
    f.render_widget(block, board);

    let Some(keymap) = app.keys.keymap.clone() else {
        let msg = if app.keys.loading {
            "Leyendo el mapa de teclas…".to_string()
        } else if let Some(e) = &app.keys.error {
            format!("⚠ {e}\n\nConecta el teclado (cable o dongle) y pulsa «↻ Leer».")
        } else {
            "Pulsa «↻ Leer» para cargar el mapa de teclas.".to_string()
        };
        f.render_widget(
            Paragraph::new(msg).alignment(Alignment::Center).wrap(Wrap { trim: true }).fg(DIM),
            inner.inner(ratatui::layout::Margin::new(2, inner.height / 3)),
        );
        return;
    };

    // keyboard drawing: each key upright at its (rotated) position
    let lay = &app.keys.layout;
    let ux = ((inner.width as f32 / lay.width).floor()).clamp(3.0, 9.0);
    let lines = lay.lines as f32;
    let uy = if inner.height as f32 >= lines * 3.0 { 3.0 } else { 2.0 };
    let total_w = (lay.width * ux).round() as u16;
    let total_h = (lines * uy).round() as u16;
    let ox = inner.x + inner.width.saturating_sub(total_w) / 2;
    let oy = inner.y + inner.height.saturating_sub(total_h) / 2;
    let layer = app.keys.layer;
    let selected = app.keys.selected;
    let mut hits = vec![];
    let mut order: Vec<&crate::layout::KeyPos> = lay.keys.iter().collect();
    order.sort_by(|a, b| a.line.cmp(&b.line).then(a.x.total_cmp(&b.x)));
    let mut line_end: (u8, u16) = (u8::MAX, 0);
    for k in order {
        let mut x = ox + (k.x * ux).round() as u16;
        // keep a one-column gap from the previous key on the same line
        if line_end.0 == k.line {
            x = x.max(line_end.1 + 1);
        }
        let y = oy + (k.line as f32 * uy).round() as u16;
        let w = ((k.w * ux).round() as u16).saturating_sub(1).max(2);
        let h = (uy as u16).saturating_sub(1).max(1);
        line_end = (k.line, x + w);
        let r = Rect { x, y, width: w, height: h }.intersection(inner);
        if r.is_empty() {
            continue;
        }
        let code = keymap.get(layer, k.row, k.col).unwrap_or(0);
        let (label, _) = app.keys.describe(code);
        let label: String = label.chars().take(r.width as usize).collect();
        let style = key_style(code, selected == Some((k.row, k.col)));
        let mut lines = vec![Line::from(label)];
        if r.height > 1 {
            lines.insert(0, Line::from(""));
        }
        f.render_widget(Paragraph::new(lines).alignment(Alignment::Center).style(style), r);
        hits.push((r, Action::KeySelect(k.row, k.col)));
    }
    app.hits.extend(hits);

    // selected key
    let info_lines = match selected.and_then(|(r, c)| keymap.get(layer, r, c).map(|code| (r, c, code))) {
        Some((r, c, code)) => {
            let (label, name) = app.keys.describe(code);
            vec![
                Line::from(vec![
                    Span::styled(format!(" Capa {layer} · tecla {r},{c}: "), Style::new().fg(DIM)),
                    Span::styled(label, Style::new().fg(ACCENT).bold()),
                    Span::raw(format!("  {name}  ")),
                    Span::styled(format!("0x{code:04X}"), Style::new().fg(DIM)),
                ]),
                Line::from(" Elige abajo el nuevo valor: se escribe al instante y se puede deshacer.").fg(DIM),
            ]
        }
        None => vec![Line::from(" Haz clic en una tecla del dibujo para cambiarla.").fg(DIM)],
    };
    f.render_widget(Paragraph::new(info_lines), Rect { y: info.y + 1, height: 2, ..info });

    // palette: categories + keycodes
    let block = panel("Asignar");
    let pin = block.inner(palette);
    f.render_widget(block, palette);
    let [cats, codes] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(pin);
    let cur = app.keys.category;
    button_row(
        f,
        app,
        cats,
        Category::ALL.iter().map(|&c| (c.title().to_string(), Action::KeyCategory(c), c == cur)).collect(),
    );
    let current = selected.and_then(|(r, c)| keymap.get(layer, r, c));
    let items = app
        .keys
        .palette()
        .into_iter()
        .map(|(code, label, _)| (label, Action::KeyAssign(code), Some(code) == current))
        .collect();
    let left = button_flow(f, app, Rect { y: codes.y + 1, height: codes.height.saturating_sub(1), ..codes }, items);
    if left > 0 {
        f.render_widget(Paragraph::new(format!("(+{left} más: agranda la ventana)")).fg(DIM), Rect { height: 1, ..codes });
    }
}

// -------------------------------------------------------------------- rgb

fn level_bar(value: u8, width: u16) -> String {
    let filled = (value as u32 * width as u32 / 255) as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(width as usize - filled))
}

fn draw_rgb(f: &mut Frame, app: &mut App, area: Rect) {
    use super::rgb::{effect_name, hsv_to_rgb, RgbChange, PRESETS};
    let block = panel("Iluminación");
    let inner = block.inner(area).inner(ratatui::layout::Margin::new(1, 0));
    f.render_widget(block, area);

    let Some(l) = app.rgb.lighting else {
        let msg = if app.rgb.loading {
            "Leyendo la iluminación…".to_string()
        } else if let Some(e) = &app.rgb.error {
            format!("⚠ {e}")
        } else {
            String::new()
        };
        let [m, b] = Layout::vertical([Constraint::Length(3), Constraint::Length(1)])
            .areas(inner.inner(ratatui::layout::Margin::new(1, inner.height / 3)));
        f.render_widget(Paragraph::new(msg).alignment(Alignment::Center).wrap(Wrap { trim: true }).fg(DIM), m);
        let bw = 10.min(b.width);
        button_row(f, app, Rect { x: b.x + (b.width - bw) / 2, width: bw, ..b }, vec![("↻ Leer".into(), Action::RgbRead, false)]);
        return;
    };

    let [eff_t, eff, _, bri, spd, _, col_t, swatch, presets, hue, sat, _, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(inner);

    f.render_widget(Paragraph::new("Efecto").fg(ACCENT).bold(), eff_t);
    let effects: Vec<(String, Action, bool)> = app
        .keys
        .layout
        .effects
        .iter()
        .enumerate()
        .map(|(i, e)| (effect_name(e), Action::Rgb(RgbChange::Effect(i as u8)), i as u8 == l.effect))
        .collect();
    button_flow(f, app, eff, effects);

    let slider = |f: &mut Frame, app: &mut App, r: Rect, name: &str, v: u8, minus: RgbChange, plus: RgbChange| {
        let [lab, rest] = Layout::horizontal([Constraint::Length(12), Constraint::Min(10)]).areas(r);
        f.render_widget(Paragraph::new(name.to_string()).fg(DIM), lab);
        let bar_w = rest.width.saturating_sub(18).min(40);
        button_row(
            f,
            app,
            rest,
            vec![
                ("−".into(), Action::Rgb(minus), false),
                (format!("{} {v:>3}", level_bar(v, bar_w)), Action::RgbRead, false),
                ("+".into(), Action::Rgb(plus), false),
            ],
        );
    };
    // small values suggest the firmware uses a short speed range
    let sstep = if l.speed <= 8 { 1 } else { 16 };
    slider(f, app, bri, "Brillo", l.brightness, RgbChange::Brightness(-16), RgbChange::Brightness(16));
    slider(f, app, spd, "Velocidad", l.speed, RgbChange::Speed(-sstep), RgbChange::Speed(sstep));

    f.render_widget(Paragraph::new("Color").fg(ACCENT).bold(), col_t);
    let (r, g, b) = hsv_to_rgb(l.hue, l.sat, 255);
    f.render_widget(
        Paragraph::new(format!(" tono {} · saturación {} ", l.hue, l.sat)).style(Style::new().bg(Color::Rgb(r, g, b)).fg(
            if (r as u32 * 3 + g as u32 * 6 + b as u32) > 1100 { Color::Black } else { Color::White },
        )),
        Rect { width: swatch.width.min(40), height: 1, ..swatch },
    );
    let mut x = presets.x;
    let mut hits = vec![];
    for &(name, h, s) in PRESETS {
        let (r, g, b) = hsv_to_rgb(h, s, 255);
        let w = name.chars().count() as u16 + 2;
        if x + w > presets.right() {
            break;
        }
        let rect = Rect { x, width: w, ..presets };
        let fg = if (r as u32 * 3 + g as u32 * 6 + b as u32) > 1100 { Color::Black } else { Color::White };
        f.render_widget(Paragraph::new(format!(" {name} ")).style(Style::new().bg(Color::Rgb(r, g, b)).fg(fg)), rect);
        hits.push((rect, Action::Rgb(RgbChange::Color(h, s))));
        x += w + 1;
    }
    app.hits.extend(hits);
    slider(f, app, hue, "Tono", l.hue, RgbChange::Hue(-8), RgbChange::Hue(8));
    slider(f, app, sat, "Saturación", l.sat, RgbChange::Sat(-16), RgbChange::Sat(16));

    f.render_widget(
        Paragraph::new(
            "Cada cambio se aplica y se guarda en el teclado al instante. Algunos efectos usan su propio color y no hacen caso del tono.",
        )
        .fg(DIM)
        .wrap(Wrap { trim: true }),
        hint,
    );
}

// ----------------------------------------------------------------- modals

// ----------------------------------------------------------------- macros

/// Quick inserts for the macro editor: (button, text).
const MACRO_INSERTS: &[(&str, &str)] = &[
    ("Enter", "{KC_ENT}"),
    ("Tab", "{KC_TAB}"),
    ("Esc", "{KC_ESC}"),
    ("Borrar", "{KC_BSPC}"),
    ("Ctrl+C", "{KC_LCTL,KC_C}"),
    ("Ctrl+V", "{KC_LCTL,KC_V}"),
    ("Ctrl+Z", "{KC_LCTL,KC_Z}"),
    ("Ctrl+A", "{KC_LCTL,KC_A}"),
    ("Ctrl+Shift+V", "{KC_LCTL,KC_LSFT,KC_V}"),
    ("Super", "{KC_LGUI}"),
    ("{", "\\{"),
];

fn draw_macros(f: &mut Frame, app: &mut App, area: Rect) {
    let [list_area, edit_area] = Layout::horizontal([Constraint::Length(34), Constraint::Min(30)]).areas(area);

    // ---- list
    let block = panel("Macros");
    let inner = block.inner(list_area);
    f.render_widget(block, list_area);
    let [rows, buttons] = Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(inner);
    let m = &app.macros;
    if !m.loaded() {
        let msg = if m.loading {
            "Leyendo las macros…".to_string()
        } else if let Some(e) = &m.error {
            format!("⚠ {e}")
        } else {
            String::new()
        };
        f.render_widget(Paragraph::new(msg).wrap(Wrap { trim: true }).fg(DIM), rows.inner(ratatui::layout::Margin::new(1, 1)));
    } else {
        let visible = rows.height as usize;
        let first = m.selected.saturating_sub(visible.saturating_sub(1));
        let mut hits = vec![];
        for (n, i) in (first..m.count).take(visible).enumerate() {
            let r = Rect { y: rows.y + n as u16, height: 1, ..rows };
            let text = &m.drafts[i];
            let mark = if m.dirty(i) { "●" } else { " " };
            let preview: String = if text.is_empty() { "(vacía)".into() } else { text.chars().take(r.width as usize).collect() };
            let style = if i == m.selected {
                Style::new().bg(ACCENT).fg(Color::Black).add_modifier(Modifier::BOLD)
            } else if text.is_empty() {
                Style::new().fg(DIM)
            } else {
                Style::new()
            };
            let line = Line::from(vec![
                Span::styled(mark, Style::new().fg(Color::Yellow)),
                Span::raw(format!("M{i:<3}")),
                Span::raw(preview),
            ]);
            f.render_widget(Paragraph::new(line).style(style), r);
            hits.push((r, Action::MacroSelect(i)));
        }
        app.hits.extend(hits);
    }
    let dirty = app.macros.any_dirty() || app.macros.interrupted;
    let mut items = vec![("↻ Leer".to_string(), Action::MacrosRead, false)];
    if app.macros.loaded() {
        items.push(("✔ Guardar (s)".into(), Action::MacrosSave, dirty));
        items.push(("⤓ Exportar".into(), Action::MacrosExport, false));
        items.push(("⤒ Restaurar…".into(), Action::MacrosRestore, false));
    }
    button_flow(f, app, buttons, items);

    // ---- editor
    let sel = app.macros.selected;
    let title = if app.macros.loaded() { format!("Macro M{sel}") } else { "Macro".into() };
    let block = panel(&title);
    let inner = block.inner(edit_area).inner(ratatui::layout::Margin::new(1, 0));
    f.render_widget(block, edit_area);
    if !app.macros.loaded() {
        return;
    }
    let [field, tools, actions, status, _, steps_area, hint] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(3),
    ])
    .areas(inner);

    let editing = app.macros.editing;
    let text = app.macros.current().to_string();
    let field_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if editing { ACCENT } else { DIM }))
        .title(Span::styled(
            if editing { " Escribiendo — Enter o Esc para terminar " } else { " Clic o Enter para escribir " },
            Style::new().fg(if editing { ACCENT } else { DIM }),
        ));
    let fin = field_block.inner(field);
    f.render_widget(field_block, field);
    let mut spans = vec![];
    for (i, c) in text.chars().chain([' ']).enumerate() {
        let s = c.to_string();
        if editing && i == app.macros.cursor {
            spans.push(Span::styled(s, Style::new().bg(ACCENT).fg(Color::Black)));
        } else {
            spans.push(Span::raw(s));
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)).wrap(Wrap { trim: false }), fin);
    app.hits.push((field, Action::MacroEdit(true)));

    let inserts: Vec<(String, Action, bool)> =
        MACRO_INSERTS.iter().map(|(l, t)| (format!("+ {l}"), Action::MacroInsert(t.to_string()), false)).collect();
    button_flow(f, app, tools, inserts);

    let mut acts = vec![("Vaciar".to_string(), Action::MacroClear, false)];
    if app.macros.dirty(sel) {
        acts.push(("Descartar cambios".into(), Action::MacroRevert, false));
    }
    button_row(f, app, actions, acts);

    // size and validity
    let status_line = match app.macros.encode() {
        Ok(bytes) => {
            let (used, size) = (bytes.len(), app.macros.size);
            let color = if used > size { Color::Red } else { DIM };
            let mut s = vec![Span::styled(format!("Espacio: {used} de {size} bytes"), Style::new().fg(color))];
            if app.macros.any_dirty() {
                s.push(Span::styled("  · cambios sin guardar", Style::new().fg(Color::Yellow)));
            }
            Line::from(s)
        }
        Err((i, e)) => Line::from(Span::styled(format!("⚠ M{i}: {e}"), Style::new().fg(Color::Red))),
    };
    f.render_widget(Paragraph::new(status_line), status);

    let lines: Vec<Line> = match super::macros::steps(&text) {
        Ok(steps) if steps.is_empty() => vec![Line::from("Esta macro está vacía.").fg(DIM)],
        Ok(steps) => steps
            .iter()
            .enumerate()
            .map(|(n, s)| Line::from(vec![Span::styled(format!("{:>2}. ", n + 1), Style::new().fg(DIM)), Span::raw(s.clone())]))
            .collect(),
        Err(e) => vec![Line::from(Span::styled(format!("⚠ {e}"), Style::new().fg(Color::Red)))],
    };
    let steps_block = panel("Qué hace");
    let sin = steps_block.inner(steps_area);
    f.render_widget(steps_block, steps_area);
    f.render_widget(Paragraph::new(lines), sin);

    let hint_text = format!(
        "Texto tal cual, y teclas entre llaves: {{KC_ENT}} toca Enter, {{KC_LCTL,KC_C}} mantiene Ctrl y toca C. \
         Sin tildes; ñ y Ñ sí. Para usarla, asigna M{sel} a una tecla en Teclas → Macros."
    );
    f.render_widget(Paragraph::new(hint_text).wrap(Wrap { trim: true }).fg(DIM), hint);
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn draw_browser(f: &mut Frame, app: &mut App) {
    let area = centered(f.area(), 80, f.area().height.saturating_sub(4).max(10));
    f.render_widget(Clear, area);
    let Some(bs) = app.browser.as_mut() else { return };
    let title = match bs.target {
        BrowserTarget::Image(Slot::One) => "Elegir imagen para Custom1",
        BrowserTarget::Image(Slot::Two) => "Elegir imagen para Custom2",
        BrowserTarget::KeymapBackup => "Elegir respaldo del mapa de teclas",
        BrowserTarget::MacroBackup => "Elegir respaldo de macros",
    };
    let block = panel(title).border_style(Style::new().fg(ACCENT));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [path, list, btns] = Layout::vertical([Constraint::Length(1), Constraint::Min(3), Constraint::Length(1)]).areas(inner);
    f.render_widget(Paragraph::new(bs.browser.dir.display().to_string()).fg(DIM), path);

    bs.visible_rows = list.height as usize;
    bs.browser.keep_visible(bs.visible_rows);
    let mut hits = vec![];
    if let Some(e) = &bs.browser.error {
        f.render_widget(Paragraph::new(format!("⚠ {e}")).fg(Color::Red), list);
    } else if bs.browser.entries.is_empty() {
        f.render_widget(Paragraph::new("(carpeta vacía)").fg(DIM), list);
    }
    for (row, (i, e)) in bs.browser.entries.iter().enumerate().skip(bs.browser.scroll).take(list.height as usize).enumerate() {
        let r = Rect { y: list.y + row as u16, height: 1, ..list };
        let icon = if e.is_dir { "📁 " } else { "🖼  " };
        let mut style = if e.is_dir { Style::new().fg(ACCENT) } else { Style::new().fg(Color::White) };
        if i == bs.browser.selected {
            style = style.bg(BUTTON_BG).add_modifier(Modifier::BOLD);
        }
        f.render_widget(Paragraph::new(format!("{icon}{}", e.name)).style(style), r);
        hits.push((r, Action::BrowserEntry(i)));
    }
    app.hits.extend(hits);
    button_row(
        f,
        app,
        btns,
        vec![("↑ Subir carpeta".into(), Action::BrowserUp, false), ("Cancelar".into(), Action::BrowserClose, false)],
    );
}

fn draw_confirm(f: &mut Frame, app: &mut App, c: Confirm) {
    let area = centered(f.area(), 64, 11);
    f.render_widget(Clear, area);
    let block = panel("Confirmar").border_style(Style::new().fg(ACCENT));
    let inner = block.inner(area).inner(ratatui::layout::Margin::new(1, 0));
    f.render_widget(block, area);
    let lines: Vec<Line> = match c {
        Confirm::Upload => {
            let p = app.plan();
            let mut v = vec![Line::from("¿Subir a la pantalla del teclado?").bold()];
            if let Ok(p) = p {
                v.push(Line::from(format!(
                    "Custom1: {} cuadro(s) · Custom2: {} cuadro(s)",
                    p.custom1.frames.len(),
                    p.custom2.frames.len()
                )));
                v.push(Line::from(match p.interval_ms {
                    Some(ms) => format!("Velocidad: {ms} ms por cuadro"),
                    None => "Velocidad: sin cambios".into(),
                }));
            }
            v.push(Line::from(""));
            v.push(Line::from("Se reemplazan Custom1 y Custom2 (lo de fábrica no se recupera).").fg(Color::Yellow));
            v.push(Line::from("No desconectes el cable hasta que termine.").fg(DIM));
            v
        }
        Confirm::RestoreKeymap => {
            let (name, n) = match &app.keys.pending_restore {
                Some((p, k)) => (
                    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    app.keys.diff_count(k),
                ),
                None => (String::new(), 0),
            };
            vec![
                Line::from("¿Restaurar el mapa de teclas?").bold(),
                Line::from(name),
                Line::from(format!("Se cambiarán {n} teclas.")),
                Line::from(""),
                Line::from("El mapa actual ya tiene un respaldo automático de esta sesión.").fg(DIM),
            ]
        }
        Confirm::SyncClock => vec![
            Line::from("¿Escribir la hora del PC en el teclado?").bold(),
            Line::from(Local::now().format("%Y-%m-%d %H:%M:%S").to_string()),
            Line::from(""),
            Line::from("Solo cambian los bytes de la hora.").fg(DIM),
        ],
    };
    let [text, btns] = Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(inner);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), text);
    button_row(
        f,
        app,
        btns,
        vec![("Sí, continuar".into(), Action::ConfirmYes, true), ("Cancelar".into(), Action::ConfirmNo, false)],
    );
}

fn draw_job(f: &mut Frame, app: &mut App) {
    let area = centered(f.area(), 64, 9);
    f.render_widget(Clear, area);
    let Some(job) = app.job.as_ref() else { return };
    let block = panel(&job.title).border_style(Style::new().fg(ACCENT));
    let inner = block.inner(area).inner(ratatui::layout::Margin::new(1, 0));
    f.render_widget(block, area);
    let [stage, gauge, detail, btns] =
        Layout::vertical([Constraint::Length(2), Constraint::Length(1), Constraint::Length(2), Constraint::Length(1)])
            .areas(inner);
    f.render_widget(Paragraph::new(job.stage.clone()).wrap(Wrap { trim: true }), stage);
    let (ratio, label, detail_text) = match job.progress {
        Some((sent, total, rate, eta)) => (
            sent as f64 / total.max(1) as f64,
            format!("{}%", sent * 100 / total.max(1)),
            format!("{sent}/{total} paquetes · {rate:.1} KiB/s · quedan ≈ {}", fmt_duration(eta.as_secs())),
        ),
        None => (0.0, "…".into(), String::new()),
    };
    f.render_widget(Gauge::default().ratio(ratio.clamp(0.0, 1.0)).label(label).gauge_style(Style::new().fg(ACCENT).bg(BUTTON_BG)), gauge);
    f.render_widget(Paragraph::new(detail_text).fg(DIM), detail);
    if job.cancellable {
        button_row(f, app, btns, vec![("Cancelar".into(), Action::CancelJob, false)]);
    }
}

fn fmt_duration(secs: u64) -> String {
    if secs >= 60 {
        format!("{} min {} s", secs / 60, secs % 60)
    } else {
        format!("{secs} s")
    }
}
