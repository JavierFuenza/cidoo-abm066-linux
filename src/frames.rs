//! Image/GIF loading and encoding for the 96x160 portrait LCD.
//!
//! Device frame layout (ricardobeat's confirmed `lcd160x96` layout): the
//! firmware reads a landscape 160x96 RGB565 big-endian frame (row stride 320
//! bytes, 30720 bytes) padded to 32768 bytes and rotates it onto the portrait
//! screen. Device pixel (x, y) comes from portrait pixel (95 - y, x).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{bail, Context, Result};
use image::codecs::gif::GifDecoder;
use image::imageops::{self, FilterType};
use image::{AnimationDecoder, DynamicImage, ImageFormat, ImageReader, Rgb, RgbImage, RgbaImage};

pub const LCD_W: u32 = 96;
pub const LCD_H: u32 = 160;
const MEM_W: usize = 160;
const MEM_H: usize = 96;
const ROW_BYTES: usize = MEM_W * 2;
pub const FRAME_BYTES: usize = 32768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Fill the screen, cropping what does not fit.
    Cover,
    /// Show the whole image with black bars.
    Contain,
    /// Stretch to the screen (what the Windows tool does).
    Stretch,
}

impl Fit {
    pub fn next(self) -> Self {
        match self {
            Fit::Cover => Fit::Contain,
            Fit::Contain => Fit::Stretch,
            Fit::Stretch => Fit::Cover,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Fit::Cover => "rellenar",
            Fit::Contain => "completa",
            Fit::Stretch => "estirar",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub fit: Fit,
    /// Clockwise rotation applied to the source: 0, 90, 180 or 270.
    pub rotate: u16,
    pub dither: bool,
    pub max_frames: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { fit: Fit::Cover, rotate: 0, dither: false, max_frames: 80 }
    }
}

/// Frames ready for the screen: already fitted and reduced to RGB565
/// colours, so a preview shows exactly what the keyboard will show.
#[derive(Clone)]
pub struct Clip {
    pub frames: Vec<RgbImage>,
    /// Average delay of the source frames after sampling, in ms.
    pub delay_ms: u32,
    /// Frames in the source before sampling.
    pub source_frames: usize,
}

impl Clip {
    /// A single still frame taken from this clip.
    pub fn still(&self) -> Clip {
        Clip { frames: vec![self.frames[0].clone()], delay_ms: self.delay_ms, source_frames: 1 }
    }
}

pub fn load(path: &Path, opts: Options) -> Result<Clip> {
    let reader = ImageReader::open(path)
        .with_context(|| format!("no puedo abrir {}", path.display()))?
        .with_guessed_format()?;
    let (raw, delays): (Vec<RgbaImage>, Vec<u32>) = if reader.format() == Some(ImageFormat::Gif) {
        let decoder = GifDecoder::new(BufReader::new(File::open(path)?))?;
        // into_frames() composites each frame over the previous ones,
        // honouring GIF disposal and sub-rectangles.
        let frames = decoder.into_frames().collect_frames().context("GIF dañado")?;
        frames
            .into_iter()
            .map(|f| {
                let (n, d) = f.delay().numer_denom_ms();
                let ms = n.checked_div(d).unwrap_or(100);
                (f.into_buffer(), if ms == 0 { 100 } else { ms })
            })
            .unzip()
    } else {
        (vec![reader.decode().context("imagen dañada o formato no soportado")?.to_rgba8()], vec![100])
    };
    if raw.is_empty() {
        bail!("{} no tiene cuadros", path.display());
    }
    let source_frames = raw.len();
    let (raw, delay_ms) = sample(raw, &delays, opts.max_frames.max(1));
    let frames = raw.into_iter().map(|f| prepare(f, opts)).collect();
    Ok(Clip { frames, delay_ms, source_frames })
}

/// Keep at most `max` evenly spaced frames, stretching the delay so the
/// animation lasts about as long as the original.
fn sample<T>(frames: Vec<T>, delays: &[u32], max: usize) -> (Vec<T>, u32) {
    let total: u64 = delays.iter().map(|&d| d as u64).sum();
    let n = frames.len();
    if n <= max {
        return (frames, (total / n as u64) as u32);
    }
    let keep: Vec<usize> = (0..max).map(|i| i * n / max).collect();
    let kept = frames.into_iter().enumerate().filter(|(i, _)| keep.binary_search(i).is_ok()).map(|(_, f)| f).collect();
    (kept, (total / max as u64) as u32)
}

fn prepare(img: RgbaImage, opts: Options) -> RgbImage {
    let img = match opts.rotate {
        90 => imageops::rotate90(&img),
        180 => imageops::rotate180(&img),
        270 => imageops::rotate270(&img),
        _ => img,
    };
    let img = DynamicImage::ImageRgba8(img);
    let fitted = match opts.fit {
        Fit::Cover => img.resize_to_fill(LCD_W, LCD_H, FilterType::Lanczos3).to_rgba8(),
        Fit::Stretch => img.resize_exact(LCD_W, LCD_H, FilterType::Lanczos3).to_rgba8(),
        Fit::Contain => {
            let small = img.resize(LCD_W, LCD_H, FilterType::Lanczos3).to_rgba8();
            let mut canvas = RgbaImage::from_pixel(LCD_W, LCD_H, image::Rgba([0, 0, 0, 255]));
            let x = (LCD_W - small.width()) / 2;
            let y = (LCD_H - small.height()) / 2;
            imageops::overlay(&mut canvas, &small, x as i64, y as i64);
            canvas
        }
    };
    let mut rgb = flatten_on_black(&fitted);
    if opts.dither {
        dither_rgb565(&mut rgb);
    } else {
        quantize_rgb565(&mut rgb);
    }
    rgb
}

/// The LCD has no transparency: blend transparent pixels over black.
fn flatten_on_black(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0;
        let a = p[3] as u16;
        Rgb([(p[0] as u16 * a / 255) as u8, (p[1] as u16 * a / 255) as u8, (p[2] as u16 * a / 255) as u8])
    })
}

/// Nearest RGB565 level for an 8-bit channel with `bits` bits, expanded back
/// to 8 bits so that `>> (8 - bits)` recovers the stored value exactly.
fn level(v: f32, bits: u32) -> u8 {
    let max = ((1u32 << bits) - 1) as f32;
    let q = (v.clamp(0.0, 255.0) * max / 255.0).round() as u32;
    ((q << (8 - bits)) | (q >> (2 * bits - 8))) as u8
}

const BITS: [u32; 3] = [5, 6, 5];

fn quantize_rgb565(img: &mut RgbImage) {
    for p in img.pixels_mut() {
        for c in 0..3 {
            p.0[c] = level(p.0[c] as f32, BITS[c]);
        }
    }
}

/// Floyd–Steinberg error diffusion down to RGB565, to hide colour banding
/// in gradients.
fn dither_rgb565(img: &mut RgbImage) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut buf: Vec<[f32; 3]> = img.pixels().map(|p| [p.0[0] as f32, p.0[1] as f32, p.0[2] as f32]).collect();
    for y in 0..h {
        for x in 0..w {
            let old = buf[y * w + x];
            let mut new = [0u8; 3];
            for c in 0..3 {
                new[c] = level(old[c], BITS[c]);
                let err = old[c] - new[c] as f32;
                let mut push = |dx: isize, dy: usize, k: f32| {
                    let nx = x as isize + dx;
                    if nx >= 0 && (nx as usize) < w && y + dy < h {
                        buf[(y + dy) * w + nx as usize][c] += err * k;
                    }
                };
                push(1, 0, 7.0 / 16.0);
                push(-1, 1, 3.0 / 16.0);
                push(0, 1, 5.0 / 16.0);
                push(1, 1, 1.0 / 16.0);
            }
            img.put_pixel(x as u32, y as u32, Rgb(new));
        }
    }
}

/// Encode one 96x160 portrait frame as a 32768-byte device frame.
pub fn encode(frame: &RgbImage) -> Vec<u8> {
    assert_eq!(frame.dimensions(), (LCD_W, LCD_H));
    let mut out = vec![0u8; FRAME_BYTES];
    for y in 0..MEM_H {
        let sx = LCD_W - 1 - y as u32;
        for x in 0..MEM_W {
            let [r, g, b] = frame.get_pixel(sx, x as u32).0;
            let v = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
            let i = y * ROW_BYTES + x * 2;
            out[i] = (v >> 8) as u8;
            out[i + 1] = v as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_maps_portrait_to_landscape_memory() {
        let mut f = RgbImage::new(LCD_W, LCD_H);
        f.put_pixel(95, 0, Rgb([255, 0, 0])); // portrait top-right -> memory (0, 0)
        f.put_pixel(0, 159, Rgb([0, 0, 255])); // portrait bottom-left -> memory (159, 95)
        let out = encode(&f);
        assert_eq!(out.len(), FRAME_BYTES);
        assert_eq!(&out[0..2], &[0xF8, 0x00]);
        let last = 95 * ROW_BYTES + 159 * 2;
        assert_eq!(&out[last..last + 2], &[0x00, 0x1F]);
        assert!(out[MEM_H * ROW_BYTES..].iter().all(|&b| b == 0), "padding must stay zero");
    }

    #[test]
    fn quantized_levels_survive_encoding() {
        for v in 0..=255u8 {
            let r5 = level(v as f32, 5);
            let g6 = level(v as f32, 6);
            assert_eq!(level(r5 as f32, 5), r5, "level must be idempotent");
            assert_eq!(level(g6 as f32, 6), g6);
        }
        assert_eq!(level(255.0, 5), 255);
        assert_eq!(level(0.0, 6), 0);
    }

    #[test]
    fn sampling_keeps_duration() {
        let (kept, delay) = sample((0..200).collect::<Vec<_>>(), &[50; 200], 80);
        assert_eq!(kept.len(), 80);
        assert_eq!(kept[0], 0);
        assert_eq!(delay, 125); // 200 * 50 ms / 80
        let (kept, delay) = sample(vec![1, 2, 3], &[40, 60, 80], 80);
        assert_eq!(kept, vec![1, 2, 3]);
        assert_eq!(delay, 60);
    }

    #[test]
    fn transparency_becomes_black() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([200, 100, 50, 0]));
        assert_eq!(flatten_on_black(&img).get_pixel(0, 0).0, [0, 0, 0]);
    }
}
