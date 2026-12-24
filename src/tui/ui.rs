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

use super::app::{Action, App, Confirm, Interval, Level, Slot, Source2, Tab};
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
        Tab::Keys => draw_soon(f, body, "Mapa de teclas", "Fase 2: ver y cambiar el mapa de teclas y las capas (VIA)."),
        Tab::Rgb => draw_soon(f, body, "Iluminación RGB", "Fase 3: efectos, colores y brillo, después de comprobar qué acepta el firmware."),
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

fn draw_soon(f: &mut Frame, area: Rect, title: &str, text: &str) {
    let block = panel(title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(
        Paragraph::new(vec![Line::from("Próximamente").bold().fg(ACCENT), Line::from(""), Line::from(text.to_string()).fg(DIM)])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner.inner(ratatui::layout::Margin::new(2, inner.height / 3)),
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

// ----------------------------------------------------------------- modals

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn draw_browser(f: &mut Frame, app: &mut App) {
    let area = centered(f.area(), 80, f.area().height.saturating_sub(4).max(10));
    f.render_widget(Clear, area);
    let Some(bs) = app.browser.as_mut() else { return };
    let target = if bs.target == Slot::One { "Custom1" } else { "Custom2" };
    let block = panel(&format!("Elegir imagen para {target}")).border_style(Style::new().fg(ACCENT));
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
