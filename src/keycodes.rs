//! Keycodes for VIA protocol 9 (old QMK numbering; VIA app `default.ts`,
//! identical to `v10.ts` except TO(n) = 0x5010 + n).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Basic,
    Function,
    Navigation,
    Modifiers,
    Media,
    Numpad,
    Layers,
    Cidoo,
    Lighting,
    Macros,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Basic,
        Category::Function,
        Category::Navigation,
        Category::Modifiers,
        Category::Media,
        Category::Numpad,
        Category::Layers,
        Category::Cidoo,
        Category::Lighting,
        Category::Macros,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Category::Basic => "Básicas",
            Category::Function => "F1–F24",
            Category::Navigation => "Navegación",
            Category::Modifiers => "Modificadores",
            Category::Media => "Multimedia",
            Category::Numpad => "Numérico",
            Category::Layers => "Capas",
            Category::Cidoo => "CIDOO",
            Category::Lighting => "Luces",
            Category::Macros => "Macros",
        }
    }
}

pub struct Key {
    pub code: u16,
    /// Short label drawn on the key (a few columns wide).
    pub label: &'static str,
    /// Description shown in the picker and the log.
    pub name: &'static str,
    pub category: Category,
}

const fn k(code: u16, label: &'static str, name: &'static str, category: Category) -> Key {
    Key { code, label, name, category }
}

use Category::*;

pub const KC_NO: u16 = 0x0000;
pub const KC_TRNS: u16 = 0x0001;
const QK_LAYER_TAP: u16 = 0x4000;
const QK_TO: u16 = 0x5010;
const QK_MOMENTARY: u16 = 0x5100;
const QK_DEF_LAYER: u16 = 0x5200;
const QK_TOGGLE_LAYER: u16 = 0x5300;
const QK_ONE_SHOT_LAYER: u16 = 0x5400;
const QK_ONE_SHOT_MOD: u16 = 0x5500;
const QK_LAYER_TAP_TOGGLE: u16 = 0x5800;
const QK_MOD_TAP: u16 = 0x6000;
pub const QK_MACRO: u16 = 0x5F12;
pub const QK_KB: u16 = 0x5F80;

pub static KEYS: &[Key] = &[
    k(KC_NO, "✕", "Nada (desactivada)", Basic),
    k(KC_TRNS, "▽", "Transparente (usa la capa de abajo)", Basic),
    k(0x0004, "A", "A", Basic),
    k(0x0005, "B", "B", Basic),
    k(0x0006, "C", "C", Basic),
    k(0x0007, "D", "D", Basic),
    k(0x0008, "E", "E", Basic),
    k(0x0009, "F", "F", Basic),
    k(0x000a, "G", "G", Basic),
    k(0x000b, "H", "H", Basic),
    k(0x000c, "I", "I", Basic),
    k(0x000d, "J", "J", Basic),
    k(0x000e, "K", "K", Basic),
    k(0x000f, "L", "L", Basic),
    k(0x0010, "M", "M", Basic),
    k(0x0011, "N", "N", Basic),
    k(0x0012, "O", "O", Basic),
    k(0x0013, "P", "P", Basic),
    k(0x0014, "Q", "Q", Basic),
    k(0x0015, "R", "R", Basic),
    k(0x0016, "S", "S", Basic),
    k(0x0017, "T", "T", Basic),
    k(0x0018, "U", "U", Basic),
    k(0x0019, "V", "V", Basic),
    k(0x001a, "W", "W", Basic),
    k(0x001b, "X", "X", Basic),
    k(0x001c, "Y", "Y", Basic),
    k(0x001d, "Z", "Z", Basic),
    k(0x001e, "1", "1 !", Basic),
    k(0x001f, "2", "2 @", Basic),
    k(0x0020, "3", "3 #", Basic),
    k(0x0021, "4", "4 $", Basic),
    k(0x0022, "5", "5 %", Basic),
    k(0x0023, "6", "6 ^", Basic),
    k(0x0024, "7", "7 &", Basic),
    k(0x0025, "8", "8 *", Basic),
    k(0x0026, "9", "9 (", Basic),
    k(0x0027, "0", "0 )", Basic),
    k(0x0028, "Enter", "Enter", Basic),
    k(0x0029, "Esc", "Escape", Basic),
    k(0x002a, "Bksp", "Retroceso", Basic),
    k(0x002b, "Tab", "Tab", Basic),
    k(0x002c, "Space", "Espacio", Basic),
    k(0x002d, "-", "- _", Basic),
    k(0x002e, "=", "= +", Basic),
    k(0x002f, "[", "[ {", Basic),
    k(0x0030, "]", "] }", Basic),
    k(0x0031, "\\", "\\ |", Basic),
    k(0x0032, "#~", "# ~ (ISO, NUHS)", Basic),
    k(0x0033, ";", "; :", Basic),
    k(0x0034, "'", "' \"", Basic),
    k(0x0035, "`", "` ~", Basic),
    k(0x0036, ",", ", <", Basic),
    k(0x0037, ".", ". >", Basic),
    k(0x0038, "/", "/ ?", Basic),
    k(0x0039, "Caps", "Bloq Mayús", Basic),
    k(0x0064, "ñ", "ñ con el layout «cidoo» (tecla ISO < >, NUBS)", Basic),
    k(0x003a, "F1", "F1", Function),
    k(0x003b, "F2", "F2", Function),
    k(0x003c, "F3", "F3", Function),
    k(0x003d, "F4", "F4", Function),
    k(0x003e, "F5", "F5", Function),
    k(0x003f, "F6", "F6", Function),
    k(0x0040, "F7", "F7", Function),
    k(0x0041, "F8", "F8", Function),
    k(0x0042, "F9", "F9", Function),
    k(0x0043, "F10", "F10", Function),
    k(0x0044, "F11", "F11", Function),
    k(0x0045, "F12", "F12", Function),
    k(0x0068, "F13", "F13", Function),
    k(0x0069, "F14", "F14", Function),
    k(0x006a, "F15", "F15", Function),
    k(0x006b, "F16", "F16", Function),
    k(0x006c, "F17", "F17", Function),
    k(0x006d, "F18", "F18", Function),
    k(0x006e, "F19", "F19", Function),
    k(0x006f, "F20", "F20", Function),
    k(0x0070, "F21", "F21", Function),
    k(0x0071, "F22", "F22", Function),
    k(0x0072, "F23", "F23", Function),
    k(0x0073, "F24", "F24", Function),
    k(0x0046, "PrtSc", "Imprimir pantalla", Navigation),
    k(0x0047, "ScrLk", "Bloq Despl", Navigation),
    k(0x0048, "Pause", "Pausa", Navigation),
    k(0x0049, "Ins", "Insertar", Navigation),
    k(0x004a, "Home", "Inicio", Navigation),
    k(0x004b, "PgUp", "Re Pág", Navigation),
    k(0x004c, "Del", "Suprimir", Navigation),
    k(0x004d, "End", "Fin", Navigation),
    k(0x004e, "PgDn", "Av Pág", Navigation),
    k(0x0052, "↑", "Flecha arriba", Navigation),
    k(0x0051, "↓", "Flecha abajo", Navigation),
    k(0x0050, "←", "Flecha izquierda", Navigation),
    k(0x004f, "→", "Flecha derecha", Navigation),
    k(0x0065, "Menu", "Menú contextual", Navigation),
    k(0x00e0, "Ctrl", "Control izquierdo", Modifiers),
    k(0x00e1, "Shift", "Mayúscula izquierda", Modifiers),
    k(0x00e2, "Alt", "Alt izquierdo", Modifiers),
    k(0x00e3, "Super", "Super / Windows izquierdo", Modifiers),
    k(0x00e4, "RCtrl", "Control derecho", Modifiers),
    k(0x00e5, "RShift", "Mayúscula derecha", Modifiers),
    k(0x00e6, "AltGr", "Alt derecho (AltGr)", Modifiers),
    k(0x00e7, "RSuper", "Super / Windows derecho", Modifiers),
    k(0x5c16, "GEsc", "Esc; con Shift o Super da `", Modifiers),
    k(0x00a8, "Mute", "Silenciar", Media),
    k(0x00aa, "Vol-", "Bajar volumen", Media),
    k(0x00a9, "Vol+", "Subir volumen", Media),
    k(0x00ae, "Play", "Reproducir / pausa", Media),
    k(0x00ad, "Stop", "Detener", Media),
    k(0x00ac, "Prev", "Pista anterior", Media),
    k(0x00ab, "Next", "Pista siguiente", Media),
    k(0x00bc, "Rew", "Retroceder", Media),
    k(0x00bb, "FFwd", "Avanzar", Media),
    k(0x00be, "Bri-", "Bajar brillo de pantalla", Media),
    k(0x00bd, "Bri+", "Subir brillo de pantalla", Media),
    k(0x00b2, "Calc", "Calculadora", Media),
    k(0x00b1, "Mail", "Correo", Media),
    k(0x00b3, "MyPC", "Mi PC / archivos", Media),
    k(0x00b5, "WHome", "Navegador: inicio", Media),
    k(0x00b4, "WFind", "Navegador: buscar", Media),
    k(0x00b6, "WBack", "Navegador: atrás", Media),
    k(0x00b7, "WFwd", "Navegador: adelante", Media),
    k(0x00b9, "WRfsh", "Navegador: recargar", Media),
    k(0x00a6, "Sleep", "Suspender", Media),
    k(0x0053, "NumLk", "Bloq Num", Numpad),
    k(0x0054, "P/", "Numérico /", Numpad),
    k(0x0055, "P*", "Numérico *", Numpad),
    k(0x0056, "P-", "Numérico -", Numpad),
    k(0x0057, "P+", "Numérico +", Numpad),
    k(0x0058, "PEnt", "Numérico Enter", Numpad),
    k(0x0059, "P1", "Numérico 1", Numpad),
    k(0x005a, "P2", "Numérico 2", Numpad),
    k(0x005b, "P3", "Numérico 3", Numpad),
    k(0x005c, "P4", "Numérico 4", Numpad),
    k(0x005d, "P5", "Numérico 5", Numpad),
    k(0x005e, "P6", "Numérico 6", Numpad),
    k(0x005f, "P7", "Numérico 7", Numpad),
    k(0x0060, "P8", "Numérico 8", Numpad),
    k(0x0061, "P9", "Numérico 9", Numpad),
    k(0x0062, "P0", "Numérico 0", Numpad),
    k(0x0063, "P.", "Numérico .", Numpad),
    k(0x5f10, "Fn1-3", "Fn: capa 1, o 3 junto con Fn2", Layers),
    k(0x5f11, "Fn2-3", "Fn: capa 2, o 3 junto con Fn1", Layers),
    k(0x5cc2, "RGBTg", "Encender / apagar luces", Lighting),
    k(0x5cc3, "RGBMd", "Siguiente efecto", Lighting),
    k(0x5cc4, "RGBRm", "Efecto anterior", Lighting),
    k(0x5cc5, "Hue+", "Tono +", Lighting),
    k(0x5cc6, "Hue-", "Tono −", Lighting),
    k(0x5cc7, "Sat+", "Saturación +", Lighting),
    k(0x5cc8, "Sat-", "Saturación −", Lighting),
    k(0x5cc9, "Bri+", "Brillo de luces +", Lighting),
    k(0x5cca, "Bri-", "Brillo de luces −", Lighting),
    k(0x5ccb, "Spd+", "Velocidad de efecto +", Lighting),
    k(0x5ccc, "Spd-", "Velocidad de efecto −", Lighting),
];

/// Picker entries for a category, including generated layer keys and the
/// keyboard's own keycodes.
pub fn palette(category: Category, layers: u8, macros: u8, custom: &[String]) -> Vec<(u16, String, String)> {
    let mut v: Vec<(u16, String, String)> = KEYS
        .iter()
        .filter(|k| k.category == category)
        .map(|k| (k.code, k.label.to_string(), k.name.to_string()))
        .collect();
    match category {
        Category::Layers => {
            for l in 0..layers.max(1) as u16 {
                v.push((QK_MOMENTARY | l, format!("MO{l}"), format!("Capa {l} mientras se mantiene")));
                v.push((QK_TOGGLE_LAYER | l, format!("TG{l}"), format!("Activa / desactiva la capa {l}")));
                v.push((QK_TO | l, format!("TO{l}"), format!("Cambia a la capa {l}")));
                v.push((QK_ONE_SHOT_LAYER | l, format!("OSL{l}"), format!("Capa {l} para la próxima tecla")));
                v.push((QK_LAYER_TAP_TOGGLE | l, format!("TT{l}"), format!("Capa {l} al mantener, fija con toques")));
                v.push((QK_DEF_LAYER | l, format!("DF{l}"), format!("Capa {l} como capa base")));
            }
        }
        Category::Macros => {
            for m in 0..macros.min(16) as u16 {
                v.push((QK_MACRO + m, format!("M{m}"), format!("Macro {m} (se edita en la pestaña Macros)")));
            }
        }
        Category::Cidoo => {
            for (i, name) in custom.iter().enumerate().take(16) {
                v.push((QK_KB + i as u16, short(name), name.clone()));
            }
        }
        _ => {}
    }
    v
}

fn short(name: &str) -> String {
    name.split_whitespace().map(|w| w.chars().take(4).collect::<String>()).collect::<Vec<_>>().join(" ")
}

fn basic(code: u16) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

const MOD_NAMES: [&str; 4] = ["Ctrl", "Shift", "Alt", "Super"];

/// QMK 5-bit mod field: bits 0-3 = Ctrl/Shift/Alt/GUI, bit 4 = right side.
fn mods_label(m: u8) -> String {
    let side = if m & 0x10 != 0 { "R" } else { "" };
    let names: Vec<String> =
        (0..4).filter(|i| m & (1 << i) != 0).map(|i| format!("{side}{}", MOD_NAMES[i])).collect();
    names.join("+")
}

/// Short label for a key tile, and a longer description.
pub fn describe(code: u16, custom: &[String]) -> (String, String) {
    if let Some(k) = basic(code) {
        return (k.label.to_string(), k.name.to_string());
    }
    let low = (code & 0xff) as u8;
    let basic_label = |c: u8| basic(c as u16).map(|k| k.label.to_string()).unwrap_or_else(|| format!("{c:02X}"));
    let n = code & 0x1f;
    match code {
        0x0100..=0x1fff => {
            let m = ((code >> 8) & 0x1f) as u8;
            let l = format!("{}+{}", mods_label(m), basic_label(low));
            (l.clone(), format!("{l} (el firmware de este teclado ignora combinaciones)"))
        }
        0x4000..=0x4fff => {
            let layer = (code >> 8) & 0x0f;
            (format!("LT{layer}"), format!("Capa {layer} al mantener, {} al tocar", basic_label(low)))
        }
        0x5010..=0x501f => (format!("TO{}", n & 0x0f), format!("Cambia a la capa {}", n & 0x0f)),
        0x5100..=0x511f => (format!("MO{n}"), format!("Capa {n} mientras se mantiene")),
        0x5200..=0x521f => (format!("DF{n}"), format!("Capa {n} como capa base")),
        0x5300..=0x531f => (format!("TG{n}"), format!("Activa / desactiva la capa {n}")),
        0x5400..=0x541f => (format!("OSL{n}"), format!("Capa {n} para la próxima tecla")),
        0x5500..=0x55ff => ("OSM".to_string(), format!("{} para la próxima tecla", mods_label(low & 0x1f))),
        0x5800..=0x581f => (format!("TT{n}"), format!("Capa {n} al mantener, fija con toques")),
        QK_MACRO..=0x5f21 => {
            let m = code - QK_MACRO;
            (format!("M{m}"), format!("Macro {m}"))
        }
        QK_KB..=0x5f8f => {
            let i = (code - QK_KB) as usize;
            match custom.get(i) {
                Some(name) => (short(name), name.clone()),
                None => (format!("USR{i}"), format!("Código propio {i}")),
            }
        }
        0x6000..=0x7fff => {
            let m = ((code >> 8) & 0x1f) as u8;
            ("MT".to_string(), format!("{} al mantener, {} al tocar", mods_label(m), basic_label(low)))
        }
        0x5c00 => ("Boot".into(), "Modo de actualización de firmware".into()),
        _ => (format!("{code:04X}"), format!("Código 0x{code:04X} (desconocido)")),
    }
}

#[allow(dead_code)]
pub fn with_mods(mods: u8, code: u8) -> u16 {
    ((mods as u16 & 0x1f) << 8) | code as u16
}

#[allow(dead_code)]
pub fn layer_tap(layer: u8, code: u8) -> u16 {
    QK_LAYER_TAP | ((layer as u16 & 0x0f) << 8) | code as u16
}

#[allow(dead_code)]
pub fn mod_tap(mods: u8, code: u8) -> u16 {
    QK_MOD_TAP | ((mods as u16 & 0x1f) << 8) | code as u16
}

#[allow(dead_code)]
pub fn one_shot_mod(mods: u8) -> u16 {
    QK_ONE_SHOT_MOD | (mods as u16 & 0x1f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_via_protocol_9() {
        assert_eq!(describe(0x0064, &[]).0, "ñ");
        assert_eq!(describe(0x5101, &[]).0, "MO1");
        assert_eq!(describe(0x5012, &[]).0, "TO2"); // protocol < 10: TO starts at 0x5010
        assert_eq!(describe(with_mods(0x14, 0x11), &[]).0, "RAlt+N"); // RALT(KC_N) = 0x1411
        assert_eq!(with_mods(0x14, 0x11), 0x1411);
        assert_eq!(describe(layer_tap(1, 0x2c), &[]).1, "Capa 1 al mantener, Space al tocar");
        assert_eq!(describe(QK_MACRO + 3, &[]).0, "M3");
    }

    #[test]
    fn custom_keycodes_use_json_names() {
        let custom = vec!["2.4G MODE".to_string(), "Bluetooth 1".to_string()];
        assert_eq!(describe(0x5f81, &custom).1, "Bluetooth 1");
        assert_eq!(describe(0x5f81, &custom).0, "Blue 1");
        assert_eq!(describe(0x5f85, &custom).0, "USR5");
    }

    #[test]
    fn table_has_no_duplicate_codes() {
        let mut codes: Vec<u16> = KEYS.iter().map(|k| k.code).collect();
        codes.sort();
        let before = codes.len();
        codes.dedup();
        assert_eq!(before, codes.len());
    }

    #[test]
    fn layer_palette_generates_every_layer() {
        let p = palette(Category::Layers, 4, 16, &[]);
        assert!(p.iter().any(|(c, l, _)| *c == 0x5103 && l == "MO3"));
        assert!(p.iter().any(|(c, _, _)| *c == 0x5013));
    }

    #[test]
    fn macro_palette_follows_the_firmware_count() {
        let p = palette(Category::Macros, 4, 3, &[]);
        assert_eq!(p.iter().map(|e| e.0).collect::<Vec<_>>(), vec![QK_MACRO, QK_MACRO + 1, QK_MACRO + 2]);
        assert_eq!(palette(Category::Macros, 4, 40, &[]).len(), 16);
    }
}
