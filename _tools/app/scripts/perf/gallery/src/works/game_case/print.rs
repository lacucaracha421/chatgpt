//! Fit local artwork to the unfolded case, media label and back sleeve.
use super::super::Work;
use super::{Pixels, Shell};
use std::sync::OnceLock;
use swash::{
    scale::{Render, ScaleContext, Source},
    FontRef,
};

mod spine;
pub(crate) use spine::print_spine;

pub(crate) struct Inserts {
    pub back: Pixels,
    pub spread: Pixels,
    pub label: Pixels,
}

fn typeface() -> Option<FontRef<'static>> {
    static FONT: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = FONT.get_or_init(|| {
        let mut paths = Vec::<std::path::PathBuf>::new();
        #[cfg(windows)]
        if let Some(dir) = std::env::var_os("WINDIR") {
            paths.push(std::path::PathBuf::from(dir).join("Fonts/malgunbd.ttf"));
        }
        paths.extend(
            [
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
                "/usr/share/fonts/truetype/nanum/NanumGothicBold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ]
            .map(Into::into),
        );
        paths
            .iter()
            .find_map(|path| std::fs::read(path).ok())
            .unwrap_or_default()
    });
    FontRef::from_index(bytes, 0)
}

type Color = [u8; 3];
const PAPER: Color = [242, 238, 227];
const INK: Color = [31, 34, 40];
struct Sheet {
    pixels: Pixels,
    font: Option<FontRef<'static>>,
    scaler: ScaleContext,
}
impl Sheet {
    fn new(w: u32, h: u32, color: Color) -> Self {
        let mut sheet = Self {
            pixels: Pixels::new(w, h),
            font: typeface(),
            scaler: ScaleContext::new(),
        };
        sheet.rect(0, 0, w, h, color);
        sheet
    }
    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, col: Color) {
        let stride = self.pixels.width();
        let bottom = self.pixels.height().min(y + h);
        let row = self.pixels.make_mut_bytes();
        for py in y..bottom {
            for px in x..stride.min(x + w) {
                let at = ((py * stride + px) * 4) as usize;
                row[at..at + 3].copy_from_slice(&col);
                row[at + 3] = 255;
            }
        }
    }
    fn text(
        &mut self,
        text: &str,
        left: u32,
        baseline: u32,
        max_width: u32,
        size: f32,
        ink: Color,
    ) {
        let Some(font) = self.font else { return };
        let map = font.charmap();
        let metrics = font.glyph_metrics(&[]).scale(size);
        let width: f32 = text
            .chars()
            .map(|c| metrics.advance_width(map.map(c)))
            .sum();
        if width <= 0. {
            return;
        }
        let size = size * (max_width as f32 / width).clamp(0.58, 1.);
        let metrics = font.glyph_metrics(&[]).scale(size);
        let mut scaler = self.scaler.builder(font).size(size).build();
        let (w, h) = (self.pixels.width(), self.pixels.height());
        let dst = self.pixels.make_mut_bytes();
        let mut x = left as f32;
        for c in text.chars() {
            let id = map.map(c);
            let advance = metrics.advance_width(id);
            if x + advance > (left + max_width) as f32 + 0.1 {
                break;
            }
            if let Some(glyph) = Render::new(&[Source::Outline]).render(&mut scaler, id) {
                let rect = glyph.placement;
                for row in 0..rect.height {
                    let y = (baseline as i32 - rect.top + row as i32) as u32;
                    if y >= h {
                        continue;
                    }
                    for col in 0..rect.width {
                        let px = (x.round() as i32 + rect.left + col as i32) as u32;
                        if px >= w {
                            continue;
                        }
                        let a = glyph.data[(row * rect.width + col) as usize] as u32;
                        let at = ((y * w + px) * 4) as usize;
                        for i in 0..3 {
                            dst[at + i] =
                                ((ink[i] as u32 * a + dst[at + i] as u32 * (255 - a)) / 255) as u8;
                        }
                    }
                }
            }
            x += advance;
        }
    }
}

impl Inserts {
    pub(crate) fn new(
        work: &Work,
        shell: Shell,
        cover: &Pixels,
        liner: &Pixels,
        back: Option<&Pixels>,
    ) -> Self {
        let ratio = cover.width() as f32 / cover.height() as f32;
        let width = (768. * ratio).clamp(384., 1200.) as u32;
        let ratio = ratio.max(0.06);
        let back = back
            .map(|image| crop(image, (ratio - 0.017) / 0.98, 1024))
            .unwrap_or_else(|| {
                let mut page = Sheet::new(width, 768, INK);
                banner(&mut page.pixels, cover, 295);
                page.text(&work.title, 34, 369, width - 68, 40., PAPER);
                page.rect(34, 405, width - 68, 2, [111, 114, 121]);
                for (i, (label, value)) in work
                    .facts
                    .iter()
                    .filter(|(key, _)| key != "원제")
                    .take(6)
                    .enumerate()
                {
                    let y = 456 + i as u32 * 48;
                    page.text(label, 34, y, 88, 21., [173, 178, 190]);
                    page.text(value, 136, y, width - 170, 23., PAPER);
                }
                page.pixels
            });
        let spread = reverse_print(liner, shell.spread_width(ratio) / 0.98, shell);
        let label = match shell {
            Shell::Switch => crop(cover, 0.86 / (1.46 * 0.773), 374),
            Shell::PlayStation => crop(cover, 1., 768),
        };
        Self {
            back,
            spread,
            label,
        }
    }
}

fn banner(pixels: &mut Pixels, source: &Pixels, height: u32) {
    let width = pixels.width();
    let scale = (source.width() as f32 / width as f32).min(source.height() as f32 / height as f32);
    let dst = pixels.make_mut_bytes();
    for y in 0..height {
        let sy = (source.height() as f32 * 0.5 + (y as f32 - height as f32 * 0.5) * scale) as usize;
        for x in 0..width {
            let sx =
                (source.width() as f32 * 0.5 + (x as f32 - width as f32 * 0.5) * scale) as usize;
            let from = (sy.min(source.height() as usize - 1) * source.width() as usize
                + sx.min(source.width() as usize - 1))
                * 4;
            let to = ((y * width + x) * 4) as usize;
            dst[to..to + 4].copy_from_slice(&source.as_bytes()[from..from + 4]);
        }
    }
}

fn crop(image: &Pixels, aspect: f32, height: u32) -> Pixels {
    let height = (height as f32).min(2048. / aspect).round().max(1.) as u32;
    let width = (height as f32 * aspect).round().max(1.) as u32;
    let mut out = Pixels::new(width, height);
    banner(&mut out, image, height);
    out
}

// The print spans both panels plus the spine. Keep the artwork visible
// through tinted plastic without adding credits or labels over it.
fn reverse_print(image: &Pixels, aspect: f32, shell: Shell) -> Pixels {
    let mut pixels = crop(image, aspect, 768);
    let (gain, bias) = match shell {
        Shell::Switch => ([0.78, 0.31, 0.38], [47., 6., 19.]),
        Shell::PlayStation => ([0.48, 0.61, 0.83], [6., 27., 63.]),
    };
    let stride = pixels.width() as usize;
    let height = pixels.height() as f32;
    for (i, p) in pixels.make_mut_bytes().chunks_exact_mut(4).enumerate() {
        let y = (i / stride) as f32 / height;
        let x = (i % stride) as f32 / stride as f32;
        let falloff = 0.67 * (1. - 0.44 * (y - 0.5).powi(2) - 0.66 * (x - 0.5).powi(2));
        let grain = ((i as u32).wrapping_mul(2654435761) >> 29) as f32 * 0.53;
        for c in 0..3 {
            p[c] = ((p[c] as f32 * gain[c] + bias[c]) * falloff + grain) as u8;
        }
        p[3] = 255;
    }
    pixels
}
