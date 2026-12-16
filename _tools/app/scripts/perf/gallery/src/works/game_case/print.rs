//! Printed inserts for the selected game only. Read public credits and the
//! same three record fields as CaseInside. No notes or provider calls.
use super::super::Work;
use super::{Pixels, Shell};
use std::sync::OnceLock;
use swash::{
    scale::{Render, ScaleContext, Source},
    FontRef,
};

pub(crate) struct Inserts {
    pub manual: Pixels,
    pub back: Pixels,
    pub lining: Pixels,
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
    fn banner(&mut self, source: &Pixels, height: u32) {
        let width = self.pixels.width();
        let scale =
            (source.width() as f32 / width as f32).min(source.height() as f32 / height as f32);
        for y in 0..height {
            let sy =
                (source.height() as f32 * 0.5 + (y as f32 - height as f32 * 0.5) * scale) as usize;
            for x in 0..width {
                let sx = (source.width() as f32 * 0.5 + (x as f32 - width as f32 * 0.5) * scale)
                    as usize;
                let from = (sy.min(source.height() as usize - 1) * source.width() as usize
                    + sx.min(source.width() as usize - 1))
                    * 4;
                let to = ((y * width + x) * 4) as usize;
                self.pixels.make_mut_bytes()[to..to + 4]
                    .copy_from_slice(&source.as_bytes()[from..from + 4]);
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
        hero: Option<&Pixels>,
        back: Option<Pixels>,
    ) -> Self {
        let ratio = cover.width() as f32 / cover.height() as f32;
        let width = (768. * ratio).clamp(384., 1200.) as u32;
        let image = hero.unwrap_or(cover);
        let mut manual = Sheet::new(width, 768, PAPER);
        manual.banner(image, 228);
        manual.text(&work.title, 40, 304, width - 80, 41., INK);
        manual.text("취 급   설 명 서", 40, 349, width - 80, 21., [94, 92, 88]);
        let label = width / 4;
        let status = match work.status.as_str() {
            "done" => "다 함",
            "playing" => "하는 중",
            "unplayed" => "안 함",
            _ => "",
        };
        let stars = work
            .score
            .map(|n| format!("★  {n:.1} / 5"))
            .unwrap_or_default();
        for (i, (name, value)) in [
            ("상태", status),
            ("내 별점", stars.as_str()),
            ("기기", &work.owned_platform),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 409 + 65 * i as u32;
            manual.rect(38, y, width - 76, 66, INK);
            manual.rect(38 + label, y + 2, width - 78 - label, 62, PAPER);
            manual.text(name, 48, y + 42, label - 17, 23., PAPER);
            manual.text(value, 54 + label, y + 42, width - 104 - label, 25., INK);
        }
        let credits = work
            .facts
            .iter()
            .filter(|(k, _)| matches!(k.as_str(), "개발사" | "배급사"))
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        manual.text(&credits, 40, 685, width - 80, 21., INK);
        if let Some((_, date)) = work.facts.iter().find(|(k, _)| k == "출시일") {
            manual.text(date, 40, 723, width - 80, 19., [94, 92, 88]);
        }
        let back = back.unwrap_or_else(|| {
            let mut page = Sheet::new(width, 768, INK);
            page.banner(image, 295);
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
        let mut lining = Sheet::new(width, 768, INK);
        let tint = shell.color();
        for (i, pixel) in lining
            .pixels
            .make_mut_bytes()
            .chunks_exact_mut(4)
            .enumerate()
        {
            let y = i as f32 / width as f32 / 768.;
            let noise = ((i as u32).wrapping_mul(2654435761) >> 29) as f32 * 0.55;
            for c in 0..3 {
                pixel[c] = (tint[c] * (0.52 - 0.22 * y) + noise + 7.) as u8;
            }
        }
        let card = matches!(shell, Shell::Switch | Shell::Switch2);
        let (label, y, span) = if card {
            ("G A M E   C A R D", 310, 217)
        } else {
            ("P U S H", 738, 103)
        };
        let x = (width - span) / 2;
        lining.text(
            label,
            x,
            y + 2,
            span,
            25.,
            tint.map(|v| (v * 0.64 + 58.) as u8),
        );
        lining.text(label, x, y, span, 25., tint.map(|v| (v * 0.27) as u8));
        Self {
            back,
            manual: manual.pixels,
            lining: lining.pixels,
        }
    }
}
