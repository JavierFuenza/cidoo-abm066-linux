//! cidoo: configure the CIDOO ABM066 keyboard from Linux.
//!
//! Screen images/GIFs and clock: vendor protocol (0xFF1C).
//! Keymap, layers, RGB and macros: VIA protocol v9 (0xFF60).

mod config;
mod frames;
mod keycodes;
mod layout;
mod macros;
mod protocol;
mod screen;
mod tui;
mod via;

use std::path::PathBuf;

/// `~/.local/share/cidoo`, created on demand; config backups go here.
pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    let dir = base.join("cidoo");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn main() -> anyhow::Result<()> {
    let mut debug = false;
    let mut initial = None;
    let mut tab = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--debug" => debug = true,
            t if t.starts_with("--tab=") => tab = Some(t["--tab=".len()..].to_lowercase()),
            "-h" | "--help" => {
                println!(
                    "cidoo: configura el teclado CIDOO ABM066 desde Linux (TUI con mouse)\n\n\
                     Uso: cidoo [--debug] [--tab=pantalla|reloj|teclas|rgb|macros] [IMAGEN_O_GIF]\n\n\
                     IMAGEN_O_GIF se carga en Custom1 al abrir.\n\
                     Conecta el teclado por cable USB con el interruptor en WIRED.\n\
                     Atajos: 1-5 pestañas · o/p elegir Custom1/Custom2 · u subir · h sincronizar hora · z deshacer tecla\n\
                     \x20       r leer teclado · a ajuste · g rotación · d tramado · q salir\n\
                     \x20       Macros: ↑/↓ elegir · Enter o e escribir · s guardar"
                );
                return Ok(());
            }
            other if other.starts_with('-') => anyhow::bail!("opción desconocida: {other} (usa --help)"),
            path => initial = Some(PathBuf::from(path)),
        }
    }
    if debug {
        // packet dumps go to stderr; redirect it to keep the TUI clean:
        //   cidoo --debug 2> /tmp/cidoo.log
        eprintln!("cidoo: modo depuración");
    }
    tui::run(debug, initial, tab.as_deref())
}
