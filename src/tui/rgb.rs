//! "RGB" tab: lighting effect, brightness, speed and colour over VIA.

use std::thread;

use super::app::{App, Msg};
use crate::via::{light, Lighting, Via};

#[derive(Default)]
pub struct RgbState {
    pub lighting: Option<Lighting>,
    pub error: Option<String>,
    pub loading: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RgbChange {
    Effect(u8),
    Brightness(i16),
    Speed(i16),
    Hue(i16),
    Sat(i16),
    /// Hue and saturation together (colour presets).
    Color(u8, u8),
}

/// Spanish names for CIDOO's effect identifiers.
pub fn effect_name(id: &str) -> String {
    let es = match id {
        "OFF_MODE" => "Apagado",
        "WAVE_MODE" => "Ola",
        "COLOUR_CLOUD_MODE" => "Nube de colores",
        "VORTEX_MODE" => "Vórtice",
        "MIX_COLOUR_MODE" => "Mezcla",
        "BREATHE_MODE" => "Respiración",
        "LIGHT_MODE" => "Fijo",
        "SLOWLY_OFF_MODE" => "Apagado lento",
        "STONE_MODE" => "Piedra",
        "LASER_MODE" => "Láser",
        "STARRY_MODE" => "Estrellas",
        "FLOWERS_OPEN_MODE" => "Flores",
        "TRAVERSE_MODE" => "Recorrido",
        "WAVE_BAR_MODE" => "Barra",
        "METEOR_MODE" => "Meteoro",
        "RAIN_MODE" => "Lluvia",
        "SCAN_MODE" => "Escáner",
        "TRIGGER_COLOUR_MODE" => "Color al pulsar",
        "CENTER_SPREAD_MODE" => "Desde el centro",
        other => return other.trim_end_matches("_MODE").replace('_', " ").to_lowercase(),
    };
    es.to_string()
}

/// QMK HSV (0–255 each) to RGB, at full value, for the colour swatch.
pub fn hsv_to_rgb(h: u8, s: u8, v: u8) -> (u8, u8, u8) {
    let (h, s, v) = (h as f32 / 255.0 * 360.0, s as f32 / 255.0, v as f32 / 255.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0..60 => (c, x, 0.0),
        60..120 => (x, c, 0.0),
        120..180 => (0.0, c, x),
        180..240 => (0.0, x, c),
        240..300 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |f: f32| ((f + m) * 255.0).round() as u8;
    (to(r), to(g), to(b))
}

/// Colour presets: (name, hue, saturation) in QMK's 0–255 scale.
pub const PRESETS: &[(&str, u8, u8)] = &[
    ("Rojo", 0, 255),
    ("Naranjo", 21, 255),
    ("Amarillo", 43, 255),
    ("Verde", 85, 255),
    ("Cian", 128, 255),
    ("Azul", 170, 255),
    ("Morado", 191, 255),
    ("Rosado", 234, 200),
    ("Blanco", 0, 0),
];

fn step(v: u8, delta: i16) -> u8 {
    (v as i16 + delta).clamp(0, 255) as u8
}

impl App {
    pub fn rgb_read(&mut self) {
        if self.rgb.loading {
            return;
        }
        self.rgb.loading = true;
        let tx = self.tx.clone();
        let debug = self.debug;
        thread::spawn(move || {
            #[cfg(debug_assertions)]
            if std::env::var_os("CIDOO_DEMO_KEYMAP").is_some() {
                let l = Lighting { brightness: 200, effect: 1, speed: 2, hue: 170, sat: 255 };
                let _ = tx.send(Msg::Lighting(Ok(l)));
                return;
            }
            let r = Via::open_auto(debug).and_then(|mut v| v.read_lighting());
            let _ = tx.send(Msg::Lighting(r.map_err(|e| format!("{e:#}"))));
        });
    }

    pub(super) fn rgb_loaded(&mut self, r: Result<Lighting, String>) {
        self.rgb.loading = false;
        match r {
            Ok(l) => {
                self.rgb.lighting = Some(l);
                self.rgb.error = None;
            }
            Err(e) => {
                self.rgb.error = Some(e.clone());
                self.warn(e);
            }
        }
    }

    pub fn rgb_change(&mut self, change: RgbChange) {
        let Some(mut l) = self.rgb.lighting else {
            self.warn("Primero lee la iluminación del teclado.");
            return;
        };
        let (id, values): (u8, Vec<u8>) = match change {
            RgbChange::Effect(e) => {
                l.effect = e;
                (light::EFFECT, vec![e])
            }
            RgbChange::Brightness(d) => {
                l.brightness = step(l.brightness, d);
                (light::BRIGHTNESS, vec![l.brightness])
            }
            RgbChange::Speed(d) => {
                l.speed = step(l.speed, d);
                (light::EFFECT_SPEED, vec![l.speed])
            }
            RgbChange::Hue(d) => {
                // hue wraps around the colour wheel
                l.hue = (l.hue as i16 + d).rem_euclid(256) as u8;
                (light::COLOR, vec![l.hue, l.sat])
            }
            RgbChange::Sat(d) => {
                l.sat = step(l.sat, d);
                (light::COLOR, vec![l.hue, l.sat])
            }
            RgbChange::Color(h, s) => {
                l.hue = h;
                l.sat = s;
                (light::COLOR, vec![h, s])
            }
        };
        let r = Via::open_auto(self.debug).and_then(|mut v| v.lighting_set(id, &values));
        match r {
            Ok(()) => self.rgb.lighting = Some(l),
            Err(e) => self.error(format!("{e:#}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_primaries() {
        assert_eq!(hsv_to_rgb(0, 255, 255), (255, 0, 0));
        assert_eq!(hsv_to_rgb(85, 255, 255).1, 255);
        assert_eq!(hsv_to_rgb(170, 255, 255).2, 255);
        assert_eq!(hsv_to_rgb(123, 0, 255), (255, 255, 255));
    }

    #[test]
    fn effect_names() {
        assert_eq!(effect_name("RAIN_MODE"), "Lluvia");
        assert_eq!(effect_name("NEW_THING_MODE"), "new thing");
    }

    #[test]
    fn steps_clamp() {
        assert_eq!(step(250, 16), 255);
        assert_eq!(step(5, -16), 0);
    }
}
