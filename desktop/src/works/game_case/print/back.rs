//! Replacement jacket for titles without a readable local back scan.
use super::{place, spine, Color, Pixels, Sheet, Work, INK};

const HEIGHT: u32 = 1024;
const WHITE: Color = [255; 3];

impl Sheet {
    // Wrap on word boundaries when possible, also allowing long CJK runs.
    pub(super) fn lines(&self, text: &str, size: f32, width: u32, limit: usize) -> Vec<String> {
        let Some(font) = self.font else {
            return Vec::new();
        };
        let map = font.charmap();
        let metrics = font.glyph_metrics(&[]).scale(size);
        let advance = |c| metrics.advance_width(map.map(c));
        let mut lines = Vec::new();
        let mut rest = text.trim();
        while !rest.is_empty() && lines.len() < limit {
            let mut used = 0.;
            let mut split = 0;
            let mut end = rest.len();
            for (index, c) in rest.char_indices() {
                if c.is_whitespace() {
                    split = index;
                }
                used += advance(c);
                if used > width as f32 {
                    end = if split > index / 2 { split } else { index };
                    break;
                }
                if c == '\n' {
                    end = index;
                    break;
                }
            }
            let mut line = rest[..end].trim_end().to_owned();
            rest = rest[end..].trim_start();
            if !rest.is_empty() && lines.len() + 1 == limit {
                line.push('…');
            }
            lines.push(line);
        }
        lines
    }

    fn device_block(&mut self, label: &str, x: u32, y: u32, accent: Color) -> u32 {
        let Some(mark) = Self::platform_mark(label) else {
            return 0;
        };
        let horizontal;
        let mark = if matches!(label, "PS4" | "PS5") {
            horizontal = image::imageops::rotate270(mark);
            &horizontal
        } else {
            mark
        };
        let h = if label == "PC" { 54 } else { 76 };
        let w = mark.width() * h / mark.height();
        let pad = (76 - h) / 2;
        self.rect(x, y, w + pad * 2, 76, accent);
        self.mark_at(mark, x + pad, y + pad, w);
        w + pad * 2 + 16
    }
}

pub(super) fn compose(
    work: &Work,
    device: &str,
    ratio: f32,
    hero: &Pixels,
    extras: &[Pixels],
) -> Pixels {
    let label = spine::platform(work, device);
    let dark = label == "PC";
    let accent = match label {
        "SWITCH" | "SWITCH 2" => [218, 24, 32],
        "PS4" | "PS5" => [9, 60, 140],
        "PC" => [32, 71, 95],
        _ => INK,
    };
    let fact = |name: &str| {
        work.facts
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, v)| v.trim())
    };
    let date = if work.kind == "AV" {
        fact("발매일")
    } else {
        fact("출시일")
    };
    let maker = if work.kind == "AV" {
        fact("제작사")
    } else {
        fact("개발사")
    };
    let publisher = fact("배급사");
    let (paper, ink, muted) = if dark {
        ([18, 21, 26], WHITE, [185, 194, 202])
    } else {
        ([246, 245, 241], INK, [77, 79, 83])
    };
    let w = (ratio * HEIGHT as f32).round().clamp(512., 1600.) as u32;
    let margin = w / 23;
    let span = w - 2 * margin;
    let mut page = Sheet::new(w, HEIGHT, paper);
    // Expand the illustration instead of reserving empty rows for missing fields.
    let details = if work.kind == "AV" {
        fact("품번")
    } else {
        fact("플랫폼")
    };
    let extra_line = if !details.is_empty() && details != device.trim() {
        details
    } else {
        ""
    };
    let compact =
        dark && span > 700 && !maker.is_empty() && (publisher.is_empty() || maker == publisher);
    let credits = !maker.is_empty() || !publisher.is_empty();
    let footer = if compact {
        HEIGHT - 160
    } else {
        HEIGHT - 120 - if credits { 82 } else { 0 } - if !extra_line.is_empty() { 54 } else { 0 }
    };
    let shots = extras.len() as u32;
    let shot_h = match shots {
        0 => 0,
        1 => 195,
        _ => (span / shots * 9 / 16).min(190),
    };
    let shot_y = footer - shot_h - 20;
    let heading = (span as f32 * 0.077).clamp(42., 62.);
    let title = page.lines(&work.title, heading, span, 2);
    let body = page.lines(&work.description, 23., span, if shots == 0 { 5 } else { 3 });
    let mut y = shot_y - 17 - body.len() as u32 * 32 - title.len() as u32 * (heading as u32 + 7);
    if !fact("원제").is_empty() {
        y -= 34;
    }
    place(
        &mut page.pixels,
        hero,
        0,
        0,
        w,
        if shots == 0 { footer } else { shot_y + 10 },
    );
    // Let the illustration fade into the typography, even on a white jacket.
    for (row, scan) in page
        .pixels
        .make_mut_bytes()
        .chunks_exact_mut(w as usize * 4)
        .take(footer as usize)
        .enumerate()
    {
        let t = ((row as f32 - y as f32 + 215.) / 260.).clamp(0., 1.);
        let a = 0.94 * t * t * (3. - 2. * t);
        for p in scan.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] = (p[c] as f32 * (1. - a) + [10., 14., 21.][c] * a) as u8;
            }
            p[3] = 255;
        }
    }
    page.rect(margin, y - 14, span / 7, 5, accent);
    for line in title {
        y += heading as u32 + 7;
        page.text(&line, margin, y - 6, span, heading, WHITE);
    }
    if !fact("원제").is_empty() {
        y += 34;
        page.text(fact("원제"), margin, y - 6, span, 24., [210, 220, 229]);
    }
    for line in body {
        y += 32;
        page.text(&line, margin, y, span, 23., [238, 240, 244]);
    }
    for (i, image) in extras.iter().enumerate() {
        let left = margin + (span + 10) * i as u32 / shots;
        let right = margin + (span + 10) * (i as u32 + 1) / shots - 10;
        page.rect(left, shot_y, right - left, shot_h, [205, 208, 211]);
        place(
            &mut page.pixels,
            image,
            left + 2,
            shot_y + 2,
            right - left - 4,
            shot_h - 4,
        );
    }

    page.rect(0, footer, w, 6, accent);
    let stamp = if date.is_empty() {
        0
    } else {
        span.min(640) / 3
    };
    let mut top = footer + 20;
    if compact {
        let start = margin + page.device_block(label, margin, top + 21, accent);
        page.text("PC", start, top + 70, 56, 35., ink);
        let x = start + 90;
        let width = w - margin - stamp - x - 10;
        page.rect(x - 20, top + 2, 1, 110, muted);
        page.text("DEVELOPED BY", x, top + 21, width, 17., muted);
        page.text(maker, x, top + 59, width, 30., ink);
        let info = [fact("장르"), extra_line]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("   /   ");
        for (i, line) in page.lines(&info, 18., width, 2).iter().enumerate() {
            page.text(line, x, top + 87 + i as u32 * 24, width, 18., muted);
        }
        top += 21;
    } else {
        if credits {
            let pair = !publisher.is_empty() && !maker.is_empty() && maker != publisher;
            let width = if pair { (span - 14) / 2 } else { span };
            for (x, key, value) in [
                (
                    margin,
                    if work.kind == "AV" {
                        "제작사"
                    } else if maker.is_empty() {
                        "배급사"
                    } else {
                        "개발사"
                    },
                    if maker.is_empty() { publisher } else { maker },
                ),
                (
                    margin + width + 14,
                    "배급사",
                    if pair { publisher } else { "" },
                ),
            ] {
                if value.is_empty() {
                    continue;
                }
                page.rect(x, top, width, 2, ink);
                page.rect(x, top, 80, 32, ink);
                page.text(key, x + 12, top + 24, 56, 18., paper);
                page.text(value, x + 4, top + 63, width - 8, 26., ink);
            }
            top += 82;
        }
        if !extra_line.is_empty() {
            page.rect(margin, top, span, 1, muted);
            page.text(extra_line, margin, top + 32, span, 20., muted);
            top += 54;
        }
        let start = margin + page.device_block(label, margin, top, accent);
        let available = w - margin - stamp - start;
        let caption = match label {
            "SWITCH" => "Nintendo Switch",
            "SWITCH 2" => "Nintendo Switch 2",
            "PS4" => "PlayStation 4",
            "PS5" => "PlayStation 5",
            _ => label,
        };
        let genre = fact("장르");
        let show_caption = !matches!(label, "PS4" | "PS5") || (genre.is_empty() && available > 220);
        if show_caption {
            page.text(
                caption,
                start,
                top + if genre.is_empty() { 50 } else { 33 },
                available,
                32.,
                ink,
            );
        }
        if !genre.is_empty() {
            page.text(
                genre,
                start,
                top + if show_caption { 65 } else { 47 },
                available,
                21.,
                muted,
            );
        }
    }
    if stamp > 0 {
        let left = w - margin - stamp + 12;
        page.rect(left, top, stamp - 12, 76, ink);
        page.rect(left + 2, top + 31, stamp - 16, 43, paper);
        page.text("RELEASE DATE", left + 11, top + 22, stamp - 34, 17., paper);
        page.text(
            &date.replace('-', "."),
            left + 10,
            top + 62,
            stamp - 32,
            26.,
            ink,
        );
    }
    page.pixels
}
