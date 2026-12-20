//! Printed jacket for a case with no usable spine scan.
use super::{Color, Pixels, Sheet, Shell, Work, INK};

const HEIGHT: u32 = 1280;

impl Sheet {
    // Center a single line, shrinking long titles before rasterizing them.
    pub(super) fn imprint(
        &mut self,
        text: &str,
        y: u32,
        span: u32,
        size: f32,
        ink: Color,
        sideways: bool,
    ) {
        let Some(font) = self.font else { return };
        let map = font.charmap();
        let metrics = font.glyph_metrics(&[]).scale(1.);
        let units: f32 = text
            .chars()
            .map(|c| metrics.advance_width(map.map(c)))
            .sum();
        if units <= 0. {
            return;
        }
        let size = size.min((span - 2) as f32 / units);
        let run = (size * units).ceil() as u32;
        let w = self.pixels.width();
        if !sideways {
            self.text(
                text,
                (w - run) / 2,
                y + (0.37 * size) as u32,
                run + 1,
                size,
                ink,
            );
            return;
        }
        // Render along the long edge, then turn the print clockwise.
        let mut line = Sheet::new(span, w, [0; 3]);
        line.text(
            text,
            (span - run) / 2,
            w / 2 + (0.37 * size) as u32,
            run + 1,
            size,
            [255; 3],
        );
        let dst = self.pixels.make_mut_bytes();
        for (i, p) in line.pixels.as_bytes().chunks_exact(4).enumerate() {
            let a = p[0] as u32;
            if a == 0 {
                continue;
            }
            let x = w - 1 - i as u32 / span;
            let row = y + i as u32 % span;
            let off = ((row * w + x) * 4) as usize;
            for c in 0..3 {
                dst[off + c] = ((ink[c] as u32 * a + dst[off + c] as u32 * (255 - a)) / 255) as u8;
            }
        }
    }
}
// Reuse the desktop collection's retail marks. Keep decoded images off
// the UI thread and share them between shelf and full-size prints.
macro_rules! mark {
    ($file:literal) => {{
        static IMAGE: std::sync::OnceLock<image::RgbaImage> = std::sync::OnceLock::new();
        IMAGE.get_or_init(|| {
            let data = include_bytes!(concat!(
                "../../../../../_tools/app/src/collections/case/marks/",
                $file
            ));
            if $file.ends_with(".svg") {
                let pixels = slint::Image::load_from_svg_data(data)
                    .expect("case mark")
                    .to_rgba8()
                    .expect("rasterized mark");
                image::RgbaImage::from_raw(
                    pixels.width(),
                    pixels.height(),
                    pixels.as_bytes().to_vec(),
                )
                .unwrap()
            } else {
                image::load_from_memory(data).expect("case mark").to_rgba8()
            }
        })
    }};
}

const RED: Color = [218, 24, 32];
const WHITE: Color = [255; 3];

impl Sheet {
    fn mark(&mut self, logo: &image::RgbaImage, y: u32, width: u32) -> u32 {
        self.mark_at(logo, (self.pixels.width() - width) / 2, y, width)
    }

    pub(super) fn mark_at(
        &mut self,
        logo: &image::RgbaImage,
        left: u32,
        y: u32,
        width: u32,
    ) -> u32 {
        let height = (logo.height() * width + logo.width() / 2) / logo.width();
        let scaled =
            image::imageops::resize(logo, width, height, image::imageops::FilterType::Triangle);
        let stride = self.pixels.width();
        let dst = self.pixels.make_mut_bytes();
        for (x, dy, p) in scaled.enumerate_pixels() {
            let i = (((y + dy) * stride + left + x) * 4) as usize;
            let alpha = p[3] as u32;
            for c in 0..3 {
                dst[i + c] =
                    ((p[c] as u32 * alpha + dst[i + c] as u32 * (255 - alpha)) / 255) as u8;
            }
        }
        height
    }

    pub(super) fn platform_mark(label: &str) -> Option<&'static image::RgbaImage> {
        match label {
            "SWITCH" => Some(mark!("switch-head.png")),
            "SWITCH 2" => Some(mark!("switch2-head.png")),
            "PS4" => Some(mark!("ps4-head.svg")),
            "PS5" => Some(mark!("ps5-head.png")),
            "PC" => Some(mark!("steam-mark.svg")),
            _ => None,
        }
    }

    fn head(&mut self, label: &str) -> u32 {
        let w = self.pixels.width();
        match Self::platform_mark(label) {
            Some(mark) if label == "PC" => {
                // The original PC shelf uses the Steam mark. Do not claim a disc format.
                self.rect(0, 0, w, 168, [15, 18, 23]);
                self.mark(mark, 14, w * 3 / 5);
                self.imprint("PC", 79, 72, 43., WHITE, true);
                168
            }
            Some(mark) => self.mark(mark, 0, w),
            None => {
                self.rect(0, 0, w, 105, INK);
                self.imprint(label, 50, w - 12, 42., WHITE, false);
                105
            }
        }
    }

    fn foot(&mut self, work: &Work, nintendo: bool, ink: Color) -> u32 {
        let w = self.pixels.width();
        if nintendo {
            let h = w * 198 / 96;
            self.rect(0, HEIGHT - h, w, h, RED);
            self.mark(mark!("nintendo-mark.svg"), HEIGHT - h + 6, w * 44 / 96);
            return HEIGHT - h;
        }
        let credit = ["품번", "배급사", "개발사", "제작사"]
            .iter()
            .find_map(|key| {
                work.facts
                    .iter()
                    .find(|(k, v)| k == key && !v.trim().is_empty())
                    .map(|(_, v)| v.trim())
            });
        let Some(name) = credit else {
            return HEIGHT - 18;
        };
        if name.chars().count() <= 6 {
            self.imprint(name, HEIGHT - 60, w - 12, 27., ink, false);
            HEIGHT - 102
        } else {
            self.imprint(name, HEIGHT - 218, 186, 24., ink, true);
            HEIGHT - 232
        }
    }

    // Keep Han, kana and Hangul upright. Latin runs in the same title
    // read down the spine, including a subtitle such as "Switch 2 Edition".
    pub(super) fn jacket_title(
        &mut self,
        title: &str,
        top: u32,
        end: u32,
        ink: Color,
        nintendo: bool,
    ) {
        let Some(font) = self.font else { return };
        let span = end - top;
        let w = self.pixels.width();
        let map = font.charmap();
        let metrics = font.glyph_metrics(&[]).scale(1.);
        let length = |s: &str| {
            s.chars()
                .map(|c| metrics.advance_width(map.map(c)))
                .sum::<f32>()
        };
        let upright =
            |c: char| matches!(c,'가'..='힣'|'ぁ'..='ヿ'|'一'..='鿿'|'　'..='〿'|'！'..='～');
        let mut parts = Vec::new();
        let mut rest = title;
        while let Some(c) = rest.chars().next() {
            let n = if upright(c) {
                c.len_utf8()
            } else {
                rest.find(upright).unwrap_or(rest.len())
            };
            let (part, next) = rest.split_at(n);
            let units = if upright(c) { 1.09 } else { length(part) };
            parts.push((part, units, !upright(c)));
            rest = next;
        }
        let units = parts.iter().map(|(_, n, _)| *n).sum::<f32>();
        if units <= 0. {
            return;
        }
        let size = (w as f32 * if nintendo { 0.45 } else { 0.61 }).min((span - 4) as f32 / units);
        let mut y = top as f32
            + if nintendo {
                0.
            } else {
                (span as f32 - size * units) * 0.5
            };
        for (s, n, sideways) in parts {
            let h = size * n;
            if !s.trim().is_empty() {
                if sideways {
                    self.imprint(s, y.round() as u32, h.ceil() as u32 + 3, size, ink, true);
                } else {
                    self.imprint(s, (y + h * 0.5) as u32, w - 10, size, ink, false);
                }
            }
            y += h;
        }
    }
}

// Reflect a narrow strip of the actual sleeve around the fold. Choose a
// light or dark print by the cover, keeping contrast even over busy art.
fn jacket(sheet: &mut Sheet, cover: &Pixels, shell: Shell) -> Color {
    let w = sheet.pixels.width();
    let width = (cover.height() as f32 * shell.depth()).round().max(1.) as u32;
    let src = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
        cover.width(),
        cover.height(),
        cover.as_bytes(),
    )
    .unwrap();
    let edge = image::imageops::crop_imm(&src, 0, 0, width.min(cover.width()), cover.height());
    let edge = image::imageops::resize(&*edge, w, HEIGHT, image::imageops::FilterType::Triangle);
    let light = edge
        .pixels()
        .map(|p| p[0] as u64 * 3 + p[1] as u64 * 6 + p[2] as u64)
        .sum::<u64>()
        > w as u64 * HEIGHT as u64 * 1510;
    let paper = if light { WHITE } else { [7, 10, 18] };
    for (i, px) in sheet
        .pixels
        .make_mut_bytes()
        .chunks_exact_mut(4)
        .enumerate()
    {
        let x = i as u32 % w;
        let p = edge.get_pixel(w - 1 - x, i as u32 / w);
        let gain = (0.44 + 0.54 * (x as f32 / w as f32).powi(10)) * (p[3] as f32 / 255.);
        for c in 0..3 {
            px[c] = (p[c] as f32 * gain + paper[c] as f32 * (1. - gain)) as u8;
        }
    }
    if light {
        [14, 17, 23]
    } else {
        WHITE
    }
}

pub(super) fn platform<'a>(work: &Work, device: &'a str) -> &'a str {
    if work.kind == "영화" {
        return "영화";
    }
    if work.kind == "AV" {
        return "AV";
    }
    let name = device.split('·').next().unwrap_or_default().trim();
    match name.to_lowercase().replace([' ', '-'], "").as_str() {
        "nintendoswitch2" | "switch2" | "스위치2" | "닌텐도스위치2" => "SWITCH 2",
        "nintendoswitch" | "switch" | "스위치" | "닌텐도스위치" => "SWITCH",
        "playstation5" | "ps5" => "PS5",
        "playstation4" | "ps4" => "PS4",
        "pc" | "windows" | "pc(microsoftwindows)" => "PC",
        "" => "GAME",
        _ => name,
    }
}

pub(crate) fn print_spine(
    work: &Work,
    device: &str,
    shell: Shell,
    cover: &Pixels,
    large: bool,
) -> Pixels {
    let width = (HEIGHT as f32 * shell.depth() / 0.98).round() as u32;
    let mut sheet = Sheet::new(width, HEIGHT, INK);
    let label = platform(work, device);
    let nintendo = matches!(label, "SWITCH" | "SWITCH 2");
    let ink = if label == "SWITCH" {
        sheet.rect(0, 0, width, HEIGHT, RED);
        WHITE
    } else {
        jacket(&mut sheet, cover, shell)
    };
    let top = sheet.head(label);
    let end = sheet.foot(work, nintendo, ink);
    sheet.jacket_title(work.title.trim(), top + 32, end - 25, ink, nintendo);
    if large {
        return sheet.pixels;
    }
    let source =
        image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, HEIGHT, sheet.pixels.as_bytes())
            .unwrap();
    let thumb = image::imageops::thumbnail(&source, width * 384 / HEIGHT, 384);
    Pixels::clone_from_slice(thumb.as_raw(), thumb.width(), thumb.height())
}
