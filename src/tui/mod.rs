mod app;
mod browser;
mod keys;
mod macros;
mod rgb;
mod ui;

use std::io::stdout;
use std::time::Duration;

use anyhow::Result;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton,
    MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::Position;

use app::{Action, App, Confirm, Slot, Tab};

pub fn run(debug: bool, initial: Option<std::path::PathBuf>, tab: Option<&str>) -> Result<()> {
    let tab = match tab {
        None | Some("pantalla") => Tab::Screen,
        Some("reloj") => Tab::Clock,
        Some("teclas") => Tab::Keys,
        Some("rgb") => Tab::Rgb,
        Some("macros") => Tab::Macros,
        Some(other) => anyhow::bail!("pestaña desconocida: {other} (usa pantalla, reloj, teclas, rgb o macros)"),
    };
    let mut terminal = ratatui::init();
    // Ask the terminal which image protocol it speaks (kitty, sixel...)
    // before the event loop starts reading stdin.
    let picker = ratatui_image::picker::Picker::from_query_stdio().ok();
    execute!(stdout(), EnableMouseCapture)?;
    // make sure a panic does not leave the terminal capturing the mouse
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        hook(info);
    }));

    let mut app = App::new(debug, picker);
    if let Some(path) = initial {
        app.preload(path);
    }
    app.act(Action::Tab(tab));
    let result = (|| -> Result<()> {
        while !app.quit {
            app.tick();
            terminal.draw(|f| ui::draw(f, &mut app))?;
            if event::poll(Duration::from_millis(40))? {
                handle(&mut app, event::read()?);
            }
        }
        Ok(())
    })();

    let _ = execute!(stdout(), DisableMouseCapture);
    if app.uses_kitty() {
        // free the preview images kept in kitty's memory
        use std::io::Write;
        let _ = write!(stdout(), "\x1b_Ga=d,d=A\x1b\\");
        let _ = stdout().flush();
    }
    ratatui::restore();
    result
}

fn handle(app: &mut App, ev: Event) {
    match ev {
        Event::Mouse(m) => match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let pos = Position::new(m.column, m.row);
                if let Some(action) = app.hits.iter().rev().find(|(r, _)| r.contains(pos)).map(|(_, a)| a.clone()) {
                    app.act(action);
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let d = if matches!(m.kind, MouseEventKind::ScrollUp) { -3 } else { 3 };
                if let Some(b) = app.browser.as_mut() {
                    b.browser.scroll_by(d, b.visible_rows);
                }
            }
            _ => {}
        },
        Event::Key(k) if k.kind == KeyEventKind::Press => {
            if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
                if app.busy() {
                    app.act(Action::CancelJob);
                } else {
                    app.act(Action::Quit);
                }
                return;
            }
            if let Some(b) = app.browser.as_mut() {
                let rows = b.visible_rows;
                match k.code {
                    KeyCode::Esc => app.act(Action::BrowserClose),
                    KeyCode::Up => b.browser.move_selection(-1, rows),
                    KeyCode::Down => b.browser.move_selection(1, rows),
                    KeyCode::PageUp => b.browser.move_selection(-(rows as isize), rows),
                    KeyCode::PageDown => b.browser.move_selection(rows as isize, rows),
                    KeyCode::Backspace | KeyCode::Left => app.act(Action::BrowserUp),
                    KeyCode::Enter | KeyCode::Right => {
                        let i = b.browser.selected;
                        app.act(Action::BrowserEntry(i));
                    }
                    _ => {}
                }
                return;
            }
            if app.confirm.is_some() {
                match k.code {
                    KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('y') => app.act(Action::ConfirmYes),
                    KeyCode::Esc | KeyCode::Char('n') => app.act(Action::ConfirmNo),
                    _ => {}
                }
                return;
            }
            if app.tab == Tab::Macros && app.macros.editing {
                edit_macro(app, k.code, k.modifiers);
                return;
            }
            if app.busy() {
                if k.code == KeyCode::Esc {
                    app.act(Action::CancelJob);
                }
                return;
            }
            let action = match k.code {
                KeyCode::Char('q') | KeyCode::Esc => Action::Quit,
                KeyCode::Char('1') => Action::Tab(Tab::Screen),
                KeyCode::Char('2') => Action::Tab(Tab::Clock),
                KeyCode::Char('3') => Action::Tab(Tab::Keys),
                KeyCode::Char('4') => Action::Tab(Tab::Rgb),
                KeyCode::Char('5') => Action::Tab(Tab::Macros),
                KeyCode::Tab => {
                    let i = Tab::ALL.iter().position(|t| *t == app.tab).unwrap_or(0);
                    Action::Tab(Tab::ALL[(i + 1) % Tab::ALL.len()])
                }
                KeyCode::Char('r') => Action::ReadDevice,
                KeyCode::Char('o') => Action::Pick(Slot::One),
                KeyCode::Char('p') => Action::Pick(Slot::Two),
                KeyCode::Char('a') => Action::CycleFit,
                KeyCode::Char('g') => Action::CycleRotate,
                KeyCode::Char('d') => Action::ToggleDither,
                KeyCode::Char('u') => Action::Ask(Confirm::Upload),
                KeyCode::Char('h') => Action::Ask(Confirm::SyncClock),
                KeyCode::Char('z') if app.tab == Tab::Keys => Action::KeysUndo,
                KeyCode::Enter | KeyCode::Char('e') if app.tab == Tab::Macros => Action::MacroEdit(true),
                KeyCode::Char('s') if app.tab == Tab::Macros => Action::MacrosSave,
                KeyCode::Up if app.tab == Tab::Macros => Action::MacroSelect(app.macros.selected.saturating_sub(1)),
                KeyCode::Down if app.tab == Tab::Macros => Action::MacroSelect(app.macros.selected + 1),
                _ => return,
            };
            app.act(action);
        }
        _ => {}
    }
}

/// Keys while the macro editor has the focus.
fn edit_macro(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    let m = &mut app.macros;
    match code {
        KeyCode::Esc | KeyCode::Enter => m.editing = false,
        KeyCode::Left => m.move_cursor(-1),
        KeyCode::Right => m.move_cursor(1),
        KeyCode::Home => m.cursor_home(),
        KeyCode::End => m.cursor_end(),
        KeyCode::Backspace => m.backspace(),
        KeyCode::Delete => m.delete(),
        KeyCode::Up | KeyCode::Down => {
            m.editing = false;
            let i = if code == KeyCode::Up { m.selected.saturating_sub(1) } else { m.selected + 1 };
            m.select(i);
        }
        KeyCode::Char(c) if !mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
            m.insert(c.encode_utf8(&mut [0; 4]))
        }
        _ => {}
    }
}
