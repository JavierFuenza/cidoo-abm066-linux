//! VIA macros for protocol < 11 (the ABM066 speaks 9).
//!
//! The keyboard keeps every macro in one buffer, each ended by a 0 byte.
//! Inside a macro, printable ASCII is typed as text and three prefixes
//! act on a basic keycode: 1 = tap, 2 = press, 3 = release. Delays only
//! exist from protocol 11 on. Reference: the-via/app macro-api.ts.
//!
//! In the editor a macro is written the way VIA writes it:
//! `Hola{KC_ENT}` types "Hola" and taps Enter, `{KC_LCTL,KC_C}` holds
//! Ctrl, taps C and releases Ctrl. Beyond VIA: `{+KC_X}` / `{-KC_X}` press
//! or release one key, `{#NN}` is a raw byte, `\\` is a backslash where
//! one could be mistaken for an escape, and ñ / Ñ are typed with the
//! key that the `cidoo` xkb layout turns into ñ (KC_NUBS).

const TAP: u8 = 1;
const DOWN: u8 = 2;
const UP: u8 = 3;
const END: u8 = 0;
const KC_NUBS: u8 = 0x64;
const KC_LSFT: u8 = 0xe1;
const ENYE: [u8; 2] = [TAP, KC_NUBS];
const ENYE_UPPER: [u8; 6] = [DOWN, KC_LSFT, TAP, KC_NUBS, UP, KC_LSFT];

/// Split the keyboard's buffer into `count` macros (bytes without the
/// terminator). Every 0 ends a macro, even right after a prefix: the
/// firmware finds macro N by counting zeros. Bytes after the last
/// terminator are ignored.
pub fn split_buffer(buf: &[u8], count: usize) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = buf.split(|&b| b == END).map(<[u8]>::to_vec).collect();
    out.pop(); // the piece after the last terminator
    out.truncate(count);
    out.resize(count, vec![]);
    out
}

/// Join macros into the buffer layout, each followed by a terminator.
pub fn join_buffer(macros: &[Vec<u8>]) -> Vec<u8> {
    macros.iter().flat_map(|m| m.iter().copied().chain([END])).collect()
}

const NAMES: &[(u8, &str)] = &[
    (0x04, "KC_A"),
    (0x05, "KC_B"),
    (0x06, "KC_C"),
    (0x07, "KC_D"),
    (0x08, "KC_E"),
    (0x09, "KC_F"),
    (0x0a, "KC_G"),
    (0x0b, "KC_H"),
    (0x0c, "KC_I"),
    (0x0d, "KC_J"),
    (0x0e, "KC_K"),
    (0x0f, "KC_L"),
    (0x10, "KC_M"),
    (0x11, "KC_N"),
    (0x12, "KC_O"),
    (0x13, "KC_P"),
    (0x14, "KC_Q"),
    (0x15, "KC_R"),
    (0x16, "KC_S"),
    (0x17, "KC_T"),
    (0x18, "KC_U"),
    (0x19, "KC_V"),
    (0x1a, "KC_W"),
    (0x1b, "KC_X"),
    (0x1c, "KC_Y"),
    (0x1d, "KC_Z"),
    (0x1e, "KC_1"),
    (0x1f, "KC_2"),
    (0x20, "KC_3"),
    (0x21, "KC_4"),
    (0x22, "KC_5"),
    (0x23, "KC_6"),
    (0x24, "KC_7"),
    (0x25, "KC_8"),
    (0x26, "KC_9"),
    (0x27, "KC_0"),
    (0x28, "KC_ENT"),
    (0x29, "KC_ESC"),
    (0x2a, "KC_BSPC"),
    (0x2b, "KC_TAB"),
    (0x2c, "KC_SPC"),
    (0x2d, "KC_MINS"),
    (0x2e, "KC_EQL"),
    (0x2f, "KC_LBRC"),
    (0x30, "KC_RBRC"),
    (0x31, "KC_BSLS"),
    (0x32, "KC_NUHS"),
    (0x33, "KC_SCLN"),
    (0x34, "KC_QUOT"),
    (0x35, "KC_GRV"),
    (0x36, "KC_COMM"),
    (0x37, "KC_DOT"),
    (0x38, "KC_SLSH"),
    (0x39, "KC_CAPS"),
    (0x3a, "KC_F1"),
    (0x3b, "KC_F2"),
    (0x3c, "KC_F3"),
    (0x3d, "KC_F4"),
    (0x3e, "KC_F5"),
    (0x3f, "KC_F6"),
    (0x40, "KC_F7"),
    (0x41, "KC_F8"),
    (0x42, "KC_F9"),
    (0x43, "KC_F10"),
    (0x44, "KC_F11"),
    (0x45, "KC_F12"),
    (0x46, "KC_PSCR"),
    (0x47, "KC_SLCK"),
    (0x48, "KC_PAUS"),
    (0x49, "KC_INS"),
    (0x4a, "KC_HOME"),
    (0x4b, "KC_PGUP"),
    (0x4c, "KC_DEL"),
    (0x4d, "KC_END"),
    (0x4e, "KC_PGDN"),
    (0x4f, "KC_RGHT"),
    (0x50, "KC_LEFT"),
    (0x51, "KC_DOWN"),
    (0x52, "KC_UP"),
    (0x53, "KC_NLCK"),
    (0x54, "KC_PSLS"),
    (0x55, "KC_PAST"),
    (0x56, "KC_PMNS"),
    (0x57, "KC_PPLS"),
    (0x58, "KC_PENT"),
    (0x59, "KC_P1"),
    (0x5a, "KC_P2"),
    (0x5b, "KC_P3"),
    (0x5c, "KC_P4"),
    (0x5d, "KC_P5"),
    (0x5e, "KC_P6"),
    (0x5f, "KC_P7"),
    (0x60, "KC_P8"),
    (0x61, "KC_P9"),
    (0x62, "KC_P0"),
    (0x63, "KC_PDOT"),
    (0x64, "KC_NUBS"),
    (0x65, "KC_APP"),
    (0x66, "KC_POWER"),
    (0x67, "KC_PEQL"),
    (0x68, "KC_F13"),
    (0x69, "KC_F14"),
    (0x6a, "KC_F15"),
    (0x6b, "KC_F16"),
    (0x6c, "KC_F17"),
    (0x6d, "KC_F18"),
    (0x6e, "KC_F19"),
    (0x6f, "KC_F20"),
    (0x70, "KC_F21"),
    (0x71, "KC_F22"),
    (0x72, "KC_F23"),
    (0x73, "KC_F24"),
    (0x74, "KC_EXECUTE"),
    (0x75, "KC_HELP"),
    (0x76, "KC_MENU"),
    (0x77, "KC_SELECT"),
    (0x78, "KC_STOP"),
    (0x79, "KC_AGAIN"),
    (0x7a, "KC_UNDO"),
    (0x7b, "KC_CUT"),
    (0x7c, "KC_COPY"),
    (0x7d, "KC_PASTE"),
    (0x7e, "KC_FIND"),
    (0x82, "KC_LCAP"),
    (0x83, "KC_LNUM"),
    (0x84, "KC_LSCR"),
    (0x85, "KC_PCMM"),
    (0x86, "KC_KP_EQUAL_AS400"),
    (0x87, "KC_RO"),
    (0x88, "KC_KANA"),
    (0x89, "KC_JYEN"),
    (0x8a, "KC_HENK"),
    (0x8b, "KC_MHEN"),
    (0x8c, "KC_INT6"),
    (0x8d, "KC_INT7"),
    (0x8e, "KC_INT8"),
    (0x8f, "KC_INT9"),
    (0x90, "KC_HAEN"),
    (0x91, "KC_HANJ"),
    (0x92, "KC_LANG3"),
    (0x93, "KC_LANG4"),
    (0x94, "KC_LANG5"),
    (0x95, "KC_LANG6"),
    (0x96, "KC_LANG7"),
    (0x97, "KC_LANG8"),
    (0x98, "KC_LANG9"),
    (0x99, "KC_ERAS"),
    (0x9a, "KC_SYSREQ"),
    (0x9b, "KC_CANCEL"),
    (0x9c, "KC_CLR"),
    (0x9d, "KC_PRIOR"),
    (0xa0, "KC_OUT"),
    (0xa1, "KC_OPER"),
    (0xa2, "KC_CLEAR_AGAIN"),
    (0xa3, "KC_CRSEL"),
    (0xa4, "KC_EXSEL"),
    (0xa5, "KC_PWR"),
    (0xa6, "KC_SLEP"),
    (0xa7, "KC_WAKE"),
    (0xa8, "KC_MUTE"),
    (0xa9, "KC_VOLU"),
    (0xaa, "KC_VOLD"),
    (0xab, "KC_MNXT"),
    (0xac, "KC_MPRV"),
    (0xad, "KC_MSTP"),
    (0xae, "KC_MPLY"),
    (0xaf, "KC_MSEL"),
    (0xb0, "KC_EJCT"),
    (0xb1, "KC_MAIL"),
    (0xb2, "KC_CALC"),
    (0xb3, "KC_MYCM"),
    (0xb4, "KC_WWW_SEARCH"),
    (0xb5, "KC_WWW_HOME"),
    (0xb6, "KC_WWW_BACK"),
    (0xb7, "KC_WWW_FORWARD"),
    (0xb8, "KC_WWW_STOP"),
    (0xb9, "KC_WWW_REFRESH"),
    (0xba, "KC_WWW_FAVORITES"),
    (0xbb, "KC_MFFD"),
    (0xbc, "KC_MRWD"),
    (0xbd, "KC_BRIU"),
    (0xbe, "KC_BRID"),
    (0xc1, "KC_MCTL"),
    (0xc2, "KC_LPAD"),
    (0xe0, "KC_LCTL"),
    (0xe1, "KC_LSFT"),
    (0xe2, "KC_LALT"),
    (0xe3, "KC_LGUI"),
    (0xe4, "KC_RCTL"),
    (0xe5, "KC_RSFT"),
    (0xe6, "KC_RALT"),
    (0xe7, "KC_RGUI"),
    (0xf0, "KC_MS_UP"),
    (0xf1, "KC_MS_DOWN"),
    (0xf2, "KC_MS_LEFT"),
    (0xf3, "KC_MS_RIGHT"),
    (0xf4, "KC_MS_BTN1"),
    (0xf5, "KC_MS_BTN2"),
    (0xf6, "KC_MS_BTN3"),
    (0xf7, "KC_MS_BTN4"),
    (0xf8, "KC_MS_BTN5"),
    (0xf9, "KC_MS_WH_UP"),
    (0xfa, "KC_MS_WH_DOWN"),
    (0xfb, "KC_MS_WH_LEFT"),
    (0xfc, "KC_MS_WH_RIGHT"),
    (0xfd, "KC_MS_ACCEL0"),
    (0xfe, "KC_MS_ACCEL1"),
    (0xff, "KC_MS_ACCEL2"),
];

/// Other spellings accepted in the editor.
const ALIASES: &[(&str, u8)] = &[
    ("KC_ENTER", 0x28),
    ("KC_ESCAPE", 0x29),
    ("KC_BACKSPACE", 0x2a),
    ("KC_SPACE", 0x2c),
    ("KC_DELETE", 0x4c),
    ("KC_RIGHT", 0x4f),
    ("KC_SCRL", 0x47),
    ("KC_NUM", 0x53),
    ("KC_PGDOWN", 0x4e),
    ("KC_CTRL", 0xe0),
    ("KC_LCTRL", 0xe0),
    ("KC_RCTRL", 0xe4),
    ("KC_SHIFT", 0xe1),
    ("KC_LSHIFT", 0xe1),
    ("KC_RSHIFT", 0xe5),
    ("KC_ALT", 0xe2),
    ("KC_ALTGR", 0xe6),
    ("KC_GUI", 0xe3),
    ("KC_WIN", 0xe3),
    ("KC_SUPER", 0xe3),
    ("KC_ENYE", KC_NUBS),
];

pub fn keycode_name(kc: u8) -> String {
    NAMES.iter().find(|(c, _)| *c == kc).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("0x{kc:02X}"))
}

/// `KC_ENT`, `ent`, `Enter`, `0x28` all mean Enter.
pub fn parse_keycode(name: &str) -> Option<u8> {
    let up = name.trim().to_ascii_uppercase();
    if let Some(hex) = up.strip_prefix("0X") {
        // any byte but 0, which would end the macro early
        return u8::from_str_radix(hex, 16).ok().filter(|&k| k != END);
    }
    let full = if up.starts_with("KC_") { up } else { format!("KC_{up}") };
    NAMES.iter().map(|&(c, n)| (n, c)).chain(ALIASES.iter().copied()).find(|(n, _)| *n == full).map(|(_, c)| c)
}

/// A run of presses released in reverse order at the start of `bytes`
/// (at least two keys): the keys and how many bytes it spans.
pub fn combo_at(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    let downs: Vec<u8> = bytes.chunks(2).take_while(|c| c.len() == 2 && c[0] == DOWN).map(|c| c[1]).collect();
    let n = downs.len();
    let ups_match = n >= 2
        && bytes.len() >= 4 * n
        && bytes[2 * n..4 * n].chunks(2).zip(downs.iter().rev()).all(|(c, d)| c[0] == UP && c[1] == *d);
    ups_match.then_some((downs, 4 * n))
}

/// Bytes of one macro as editor text.
pub fn to_text(bytes: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if rest.starts_with(&ENYE_UPPER) {
            s.push('Ñ');
            i += ENYE_UPPER.len();
            continue;
        }
        if rest.starts_with(&ENYE) {
            s.push('ñ');
            i += ENYE.len();
            continue;
        }
        match rest {
            [TAP, kc, ..] => {
                s += &format!("{{{}}}", keycode_name(*kc));
                i += 2;
            }
            [DOWN, ..] => {
                if let Some((keys, len)) = combo_at(rest) {
                    let names: Vec<String> = keys.iter().map(|&k| keycode_name(k)).collect();
                    s += &format!("{{{}}}", names.join(","));
                    i += len;
                } else if let [_, kc, ..] = rest {
                    s += &format!("{{+{}}}", keycode_name(*kc));
                    i += 2;
                } else {
                    s += &format!("{{#{DOWN:02X}}}");
                    i += 1;
                }
            }
            [UP, kc, ..] => {
                s += &format!("{{-{}}}", keycode_name(*kc));
                i += 2;
            }
            [b'{', ..] => {
                s += "\\{";
                i += 1;
            }
            [b'\\', next, ..] if !(0x20..=0x7e).contains(next) || matches!(next, b'{' | b'\\') => {
                // whatever follows starts with «{» or «\»: keep it from reading as an escape
                s += "\\\\";
                i += 1;
            }
            [b, ..] if (0x20..=0x7e).contains(b) => {
                s.push(*b as char);
                i += 1;
            }
            [b, ..] => {
                s += &format!("{{#{b:02X}}}");
                i += 1;
            }
            [] => unreachable!(),
        }
    }
    s
}

/// Editor text to the bytes of one macro.
pub fn from_text(text: &str) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.peek(), Some('{' | '\\')) => {
                out.push(chars.next().unwrap_or('{') as u8);
            }
            '{' => {
                let mut block = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => block.push(ch),
                        None => return Err("falta cerrar un «{» con «}» (para escribir «{» usa «\\{»)".into()),
                    }
                }
                block_bytes(&block, &mut out)?;
            }
            'ñ' => out.extend_from_slice(&ENYE),
            'Ñ' => out.extend_from_slice(&ENYE_UPPER),
            c if (' '..='~').contains(&c) => out.push(c as u8),
            c => return Err(format!("«{c}» no se puede escribir con una macro: solo letras sin tilde, números, símbolos, ñ y Ñ")),
        }
    }
    Ok(out)
}

fn block_bytes(block: &str, out: &mut Vec<u8>) -> Result<(), String> {
    let items: Vec<&str> = block.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if items.is_empty() {
        return Err("«{}» vacío: escribe teclas dentro, como {KC_ENT}".into());
    }
    let key = |name: &str| parse_keycode(name).ok_or_else(|| format!("no conozco la tecla «{name}»"));
    let plain = items.iter().all(|s| !s.starts_with(['+', '-', '#']));
    if plain {
        let codes = items.iter().map(|s| key(s)).collect::<Result<Vec<u8>, String>>()?;
        if let [kc] = codes[..] {
            out.extend_from_slice(&[TAP, kc]);
        } else {
            codes.iter().for_each(|&kc| out.extend_from_slice(&[DOWN, kc]));
            codes.iter().rev().for_each(|&kc| out.extend_from_slice(&[UP, kc]));
        }
        return Ok(());
    }
    for item in items {
        if let Some(name) = item.strip_prefix('+') {
            out.extend_from_slice(&[DOWN, key(name)?]);
        } else if let Some(name) = item.strip_prefix('-') {
            out.extend_from_slice(&[UP, key(name)?]);
        } else if let Some(hex) = item.strip_prefix('#') {
            let b = u8::from_str_radix(hex, 16).map_err(|_| format!("«#{hex}» no es un byte en hexadecimal"))?;
            if b == END {
                return Err("el byte 00 termina la macro; no se puede usar adentro".into());
            }
            out.push(b);
        } else {
            out.extend_from_slice(&[TAP, key(item)?]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_taps() {
        assert_eq!(from_text("Hi{KC_ENT}").unwrap(), vec![b'H', b'i', TAP, 0x28]);
        assert_eq!(to_text(&[b'H', b'i', TAP, 0x28]), "Hi{KC_ENT}");
    }

    #[test]
    fn combos_hold_in_order_and_release_in_reverse() {
        let b = from_text("{KC_LCTL, KC_LSFT, t}").unwrap();
        assert_eq!(b, vec![DOWN, 0xe0, DOWN, 0xe1, DOWN, 0x17, UP, 0x17, UP, 0xe1, UP, 0xe0]);
        assert_eq!(to_text(&b), "{KC_LCTL,KC_LSFT,KC_T}");
    }

    #[test]
    fn enye_uses_the_nubs_key() {
        let b = from_text("año Ñ").unwrap();
        assert_eq!(b, vec![b'a', TAP, KC_NUBS, b'o', b' ', DOWN, KC_LSFT, TAP, KC_NUBS, UP, KC_LSFT]);
        assert_eq!(to_text(&b), "año Ñ");
    }

    #[test]
    fn escapes_and_raw_bytes_round_trip() {
        for bytes in [vec![b'{', b'}'], vec![TAP], vec![DOWN, 1, UP, 1], vec![b'\\', TAP, 0x28], vec![b'\\', b'{'], vec![b'\\', b'\\'], vec![b'C', b':', b'\\', b'x'], vec![0x04, b'x'], vec![DOWN, 0xe0, b'a'], vec![UP, 0xe0], vec![0x80]] {
            let text = to_text(&bytes);
            assert_eq!(from_text(&text).unwrap(), bytes, "{text}");
        }
    }

    #[test]
    fn errors() {
        assert!(from_text("{KC_ENT").is_err());
        assert!(from_text("{}").is_err());
        assert!(from_text("{KC_NOPE}").is_err());
        assert!(from_text("canción").is_err());
        assert!(from_text("{#00}").is_err());
        assert!(from_text("{0x00}").is_err());
    }

    #[test]
    fn keycode_spellings() {
        assert_eq!(parse_keycode("ent"), Some(0x28));
        assert_eq!(parse_keycode("Enter"), Some(0x28));
        assert_eq!(parse_keycode("0x28"), Some(0x28));
        assert_eq!(parse_keycode("KC_CLR"), Some(0x9c));
        assert_eq!(parse_keycode("KC_TRNS"), None);
        assert_eq!(to_text(b"C:\\x"), "C:\\x");
    }

    #[test]
    fn buffer_split_and_join() {
        // an unterminated tail is unwritten memory, not a macro
        let buf = [b'a', 0, TAP, 0, b'b', 0, 0xff, 0xff];
        let m = split_buffer(&buf, 4);
        assert_eq!(m, vec![vec![b'a'], vec![TAP], vec![b'b'], vec![]]);
        assert_eq!(split_buffer(&[b'a', 0, b'b', 0, b'c', 0], 2), vec![vec![b'a'], vec![b'b']]);
        let m = split_buffer(&[b'x', 0], 3);
        assert_eq!(m, vec![vec![b'x'], vec![], vec![]]);
        assert_eq!(join_buffer(&m), vec![b'x', 0, 0, 0]);
    }
}
