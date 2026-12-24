//! Physical layout from the keyboard's VIA definition (KLE format), parsed
//! the way VIA does it (the-via/reader src/kle-parser.ts): `rx`/`ry` only
//! reset the cursor's y, x keeps accumulating, and each key is rotated by
//! `r` degrees around (`rx`, `ry`).
//!
//! The terminal cannot draw rotated keys, so each key is drawn upright at
//! its rotated centre. That keeps the Alice shape recognisable.

use anyhow::{bail, Context, Result};
use serde_json::Value;

/// CIDOO's own VIA definition for the ABM066 (wired product id), from
/// https://cidootech.com (CIDOO_ABM066_USB.zip).
pub const ABM066_JSON: &str = include_str!("../assets/abm066-via.json");

#[derive(Clone, Debug, PartialEq)]
pub struct KeyPos {
    pub row: u8,
    pub col: u8,
    /// Top-left corner in key units, after rotation and normalisation.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Row of the definition this key was listed in: the terminal draws
    /// keys on these straight lines (per-key angles of 1–17° would turn
    /// every row into a staircase at character resolution).
    pub line: u8,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub name: String,
    pub rows: u8,
    pub cols: u8,
    pub keys: Vec<KeyPos>,
    pub custom_keycodes: Vec<String>,
    /// Lighting effect names; the index is the effect id.
    pub effects: Vec<String>,
    /// Size of the bounding box in key units.
    pub width: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub height: f32,
    pub lines: u8,
}

pub fn abm066() -> Layout {
    parse(ABM066_JSON).expect("embedded ABM066 definition is valid")
}

pub fn parse(json: &str) -> Result<Layout> {
    let v: Value = serde_json::from_str(json).context("definición VIA inválida")?;
    let rows = v["matrix"]["rows"].as_u64().context("falta matrix.rows")? as u8;
    let cols = v["matrix"]["cols"].as_u64().context("falta matrix.cols")? as u8;
    let custom_keycodes = v["customKeycodes"]
        .as_array()
        .map(|a| a.iter().filter_map(|c| c["name"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let effects = v["lighting"]["underglowEffects"]
        .as_array()
        .map(|a| a.iter().filter_map(|e| e[0].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let kle = v["layouts"]["keymap"].as_array().context("falta layouts.keymap")?;

    let mut keys = vec![];
    let (mut r, mut rx, mut ry) = (0.0f32, 0.0f32, 0.0f32);
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for (line, row) in kle.iter().filter_map(Value::as_array).enumerate() {
        let line = line as u8;
        let (mut w, mut h) = (1.0f32, 1.0f32);
        for item in row {
            match item {
                Value::Object(o) => {
                    let num = |k: &str| o.get(k).and_then(Value::as_f64).map(|f| f as f32);
                    if let Some(v) = num("r") {
                        r = v;
                    }
                    if let Some(v) = num("rx") {
                        rx = v;
                    }
                    if let Some(v) = num("ry") {
                        ry = v;
                    }
                    if o.contains_key("rx") || o.contains_key("ry") {
                        cy = ry;
                    }
                    if let Some(v) = num("y") {
                        cy += v;
                    }
                    if let Some(v) = num("x") {
                        cx += v;
                    }
                    if let Some(v) = num("w") {
                        w = v;
                    }
                    if let Some(v) = num("h") {
                        h = v;
                    }
                }
                Value::String(label) => {
                    // VIA labels are "row,col" in the top-left legend
                    let first = label.lines().next().unwrap_or("");
                    let mut it = first.split(',').map(|s| s.trim().parse::<u8>());
                    if let (Some(Ok(mr)), Some(Ok(mc))) = (it.next(), it.next()) {
                        if mr >= rows || mc >= cols {
                            bail!("la tecla {mr},{mc} queda fuera de la matriz {rows}x{cols}");
                        }
                        let (x, y) = (cx + rx, cy);
                        let (ccx, ccy) = rotate(x + w / 2.0, y + h / 2.0, rx, ry, r);
                        keys.push(KeyPos { row: mr, col: mc, x: ccx - w / 2.0, y: ccy - h / 2.0, w, h, line });
                    }
                    cx += w;
                    w = 1.0;
                    h = 1.0;
                }
                _ => {}
            }
        }
        cx = 0.0;
        cy += 1.0;
    }
    if keys.is_empty() {
        bail!("la definición no tiene teclas");
    }
    let min_x = keys.iter().map(|k| k.x).fold(f32::MAX, f32::min);
    let min_y = keys.iter().map(|k| k.y).fold(f32::MAX, f32::min);
    for k in &mut keys {
        k.x -= min_x;
        k.y -= min_y;
    }
    let width = keys.iter().map(|k| k.x + k.w).fold(0.0, f32::max);
    let height = keys.iter().map(|k| k.y + k.h).fold(0.0, f32::max);
    let lines = keys.iter().map(|k| k.line + 1).max().unwrap_or(0);
    Ok(Layout { name: v["name"].as_str().unwrap_or("").to_owned(), rows, cols, keys, custom_keycodes, effects, width, height, lines })
}

fn rotate(x: f32, y: f32, ox: f32, oy: f32, deg: f32) -> (f32, f32) {
    let rad = deg.to_radians();
    let (dx, dy) = (x - ox, y - oy);
    (ox + dx * rad.cos() - dy * rad.sin(), oy + dx * rad.sin() + dy * rad.cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abm066_definition_parses() {
        let l = abm066();
        assert_eq!((l.rows, l.cols), (8, 16));
        assert_eq!(l.custom_keycodes.len(), 12);
        assert_eq!(l.custom_keycodes[8], "OLED SET");
        assert_eq!(l.effects.len(), 19);
        assert_eq!(l.effects[0], "OFF_MODE");
        assert_eq!(l.keys.len(), 70);
        // every matrix position appears once
        let mut pos: Vec<(u8, u8)> = l.keys.iter().map(|k| (k.row, k.col)).collect();
        pos.sort();
        pos.dedup();
        assert_eq!(pos.len(), l.keys.len());
        // plausible size for a 65% Alice board
        assert!((19.0..23.0).contains(&l.width), "width {}", l.width);
        assert!((4.5..8.0).contains(&l.height), "height {}", l.height);
    }

    #[test]
    fn alice_halves_are_ordered_left_to_right() {
        let l = abm066();
        let x = |r, c| l.keys.iter().find(|k| k.row == r && k.col == c).unwrap().x;
        // number row: Esc(1,0) < 1 < ... < 7(1,7) < 8(1,8) < ... < Backspace area
        let row: Vec<f32> = (0..=13).map(|c| x(1, c)).collect();
        assert!(row.windows(2).all(|p| p[0] < p[1]), "{row:?}");
        // the split: 7 (left half) is left of 8 (right half)
        assert!(x(1, 7) < x(1, 8));
    }

    #[test]
    #[ignore]
    fn print_ascii() {
        let l = abm066();
        let (sx, sy) = (6.0, 2.0);
        let w = (l.width * sx) as usize + 8;
        let h = (l.height * sy) as usize + 2;
        let mut g = vec![vec![' '; w]; h];
        for k in &l.keys {
            let x = (k.x * sx).round() as usize;
            let y = (k.y * sy).round() as usize;
            let lab = format!("[{},{}]", k.row, k.col);
            for (i, ch) in lab.chars().enumerate() {
                if x + i < w { g[y][x + i] = ch; }
            }
        }
        for r in g { println!("{}", r.into_iter().collect::<String>()); }
        println!("{} x {}", l.width, l.height);
    }

    #[test]
    fn keys_on_a_line_do_not_overlap() {
        let l = abm066();
        for line in 0..l.lines {
            let mut ks: Vec<&KeyPos> = l.keys.iter().filter(|k| k.line == line).collect();
            ks.sort_by(|a, b| a.x.total_cmp(&b.x));
            for p in ks.windows(2) {
                let gap = p[1].x - (p[0].x + p[0].w);
                assert!(gap > -0.35, "line {line}: {},{} overlaps {},{} by {gap}", p[0].row, p[0].col, p[1].row, p[1].col);
            }
        }
    }

    #[test]
    fn rotation_about_origin() {
        let (x, y) = rotate(1.0, 0.0, 0.0, 0.0, 90.0);
        assert!(x.abs() < 1e-5 && (y - 1.0).abs() < 1e-5);
    }
}
