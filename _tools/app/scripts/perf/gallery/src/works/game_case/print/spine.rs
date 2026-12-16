//! Printed jacket for a case with no usable spine scan.
use super::super::spine_bleed;
use super::{Color, Pixels, Sheet, Shell, Work, INK, PAPER};

const HEIGHT: u32 = 1280;

impl Sheet {
    // Center a single line, shrinking long titles before rasterizing them.
    fn imprint(&mut self, text: &str, y: u32, span: u32, size: f32, ink: Color, sideways: bool) {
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

    fn jacket_title(&mut self, title: &str, top: u32, end: u32) {
        let width = self.pixels.width();
        let span = end - top;
        let upright = title
            .chars()
            .any(|c| matches!(c,'가'..='힣'|'ぁ'..='ヿ'|'一'..='鿿'))
            && !title.chars().any(|c| c.is_ascii_alphabetic());
        let weight = |c: char| if c.is_whitespace() { 0.47 } else { 1. };
        let cells = title.chars().map(weight).sum::<f32>();
        let step = (span as f32 / cells).min(width as f32 * 0.93);
        if upright && step >= 41. {
            let mut pen = top as f32 + (span as f32 - step * cells) * 0.5;
            for c in title.chars() {
                if !c.is_whitespace() {
                    self.imprint(
                        &c.to_string(),
                        (pen + step * 0.5) as u32,
                        width - 8,
                        step * 0.87,
                        PAPER,
                        false,
                    );
                }
                pen += step * weight(c);
            }
        } else {
            self.imprint(title, top, span, width as f32 * 0.73, PAPER, true);
        }
    }
}

fn platform<'a>(work: &Work, device: &'a str) -> &'a str {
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
    let edge = spine_bleed(cover, shell);
    let tint = shell.color();
    for (i, px) in sheet
        .pixels
        .make_mut_bytes()
        .chunks_exact_mut(4)
        .enumerate()
    {
        let y = i as u32 / width;
        let x = (i as u32 % width) as f32 / width as f32;
        let src = (y * edge.height() / HEIGHT) as usize * 4;
        // Preserve the cover palette at the fold and darken the title field.
        let mix = 0.35 + 0.53 * x.powi(5);
        for c in 0..3 {
            px[c] =
                (edge.as_bytes()[src + c] as f32 * mix + (0.12 * tint[c] + 11.) * (1. - mix)) as u8;
        }
    }
    let label = platform(work, device);
    let (band, ink) = match label {
        "SWITCH" | "SWITCH 2" => ([210, 25, 41], PAPER),
        "PS5" => (PAPER, INK),
        "PS4" => ([15, 69, 155], PAPER),
        _ => ([22, 26, 34], PAPER),
    };
    sheet.rect(0, 0, width, 118, band);
    sheet.rect(0, 118, width, 3, PAPER);
    if label.starts_with("SWITCH") {
        sheet.imprint("NINTENDO", 25, width - 10, 15., ink, false);
        sheet.imprint("SWITCH", 51, width - 8, 24., ink, false);
        if label == "SWITCH 2" {
            sheet.imprint("2", 85, width, 40., ink, false);
        } else {
            sheet.rect(width / 2 - 11, 84, 22, 3, ink);
        }
    } else {
        sheet.imprint(label, 56, width - 12, 48., ink, false);
    }
    let credit = ["품번", "배급사", "개발사", "제작사"]
        .iter()
        .find_map(|key| {
            work.facts
                .iter()
                .find(|(k, v)| k == key && !v.trim().is_empty())
                .map(|(_, v)| v.as_str())
        });
    let end = if credit.is_some() { 963 } else { 1198 };
    sheet.jacket_title(work.title.trim(), 170, end);
    sheet.rect(width / 4, end + 31, width / 2, 2, PAPER);
    if let Some(name) = credit {
        sheet.imprint(
            name,
            end + 56,
            HEIGHT - end - 86,
            31.,
            [215, 218, 224],
            true,
        );
    }
    if large {
        return sheet.pixels;
    }
    let source =
        image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, HEIGHT, sheet.pixels.as_bytes())
            .unwrap();
    let thumb = image::imageops::thumbnail(&source, width * 384 / HEIGHT, 384);
    Pixels::clone_from_slice(thumb.as_raw(), thumb.width(), thumb.height())
}
