//! Printed matter for a right-bound paperback. Never infer a volume number.
use super::{place, Pixels, Sheet, Work, INK};
const STOCK: [u8; 3] = [248, 245, 235];

pub(crate) fn book_spine(work: &Work, number: &str, cover: &Pixels, large: bool) -> Pixels {
    let h = if large { 1280 } else { 480 };
    let w = h * 14 / 182;
    let mut sheet = Sheet::new(w, h, STOCK);
    let author = field(work, "작가");
    let accent = tone(cover);
    sheet.rect(0, 0, w, h / 32, accent);
    sheet.jacket_title(&work.title, h / 19, h * 45 / 100, INK, false);
    if !number.is_empty() {
        sheet.rect(0, h * 47 / 100, w, h / 12, accent);
        sheet.imprint(number, h * 51 / 100, w - 6, w as f32 * 0.7, STOCK, false);
    }
    place(&mut sheet.pixels, cover, 0, h * 57 / 100, w, h * 16 / 100);
    sheet.jacket_title(author, h * 75 / 100, h * 94 / 100, INK, true);
    sheet.rect(0, h * 96 / 100, w, h / 25 + 1, accent);
    sheet.pixels
}

fn field<'a>(work: &'a Work, key: &str) -> &'a str {
    work.facts
        .iter()
        .find(|(k, _)| k == key)
        .map_or("", |(_, v)| v.trim())
}

fn tone(cover: &Pixels) -> [u8; 3] {
    let mut rgb = [0u32; 3];
    let mut n = 0;
    for p in cover.as_bytes().chunks_exact(4).step_by(109) {
        for c in 0..3 {
            rgb[c] += p[c] as u32;
        }
        n += 1;
    }
    rgb.map(|v| (v / n * 52 / 100 + 12) as u8)
}

pub(crate) fn book_back(work: &Work, number: &str, cover: &Pixels) -> Pixels {
    let w = width(cover);
    let ink = tone(cover);
    let mut page = Sheet::new(w, 1024, STOCK);
    page.rect(0, 0, w, 21, ink);
    page.imprint(&work.title, 168, w * 4 / 5, 42., ink, false);
    page.imprint(number, 247, w / 4, 51., ink, false);
    page.rect(w / 2 - 26, 319, 52, 3, ink);
    for (i, line) in page
        .lines(&work.description, 25., w * 3 / 4, 11)
        .iter()
        .enumerate()
    {
        page.text(line, w / 8, 410 + i as u32 * 39, w * 3 / 4, 25., INK);
    }
    page.imprint(field(work, "작가"), 861, w * 3 / 4, 30., INK, false);
    page.rect(0, 921, w, 103, ink);
    page.imprint(field(work, "출판사"), 973, w * 3 / 4, 25., STOCK, false);
    page.pixels
}

fn width(cover: &Pixels) -> u32 {
    (cover.width() as f32 / cover.height() as f32 * 1024.).clamp(400., 1200.) as u32
}

// A title leaf and a monochrome frontispiece, not a scan of a story page.
pub(crate) fn title_spread(work: &Work, number: &str, cover: &Pixels) -> Pixels {
    let w = width(cover);
    let mut title = Sheet::new(w, 1024, STOCK);
    let lines = title.lines(&work.title, 53., w * 3 / 4, 4);
    let center = 414 - (lines.len() as u32 * 67) / 2;
    for (i, line) in lines.iter().enumerate() {
        title.imprint(line, center + i as u32 * 67, w * 3 / 4, 53., INK, false);
    }
    title.rect(w / 2 - 24, 557, 48, 3, INK);
    title.imprint(number, 620, w / 3, 45., INK, false);
    title.imprint(field(work, "작가"), 727, w * 3 / 4, 28., INK, false);
    title.imprint(field(work, "출판사"), 930, w * 3 / 4, 23., INK, false);
    let mut paper = Sheet::new(w * 2, 1024, STOCK);
    place(&mut paper.pixels, &title.pixels, 0, 0, w, 1024);
    let left = w + w / 6;
    let size = w * 2 / 3;
    place(&mut paper.pixels, cover, left, 173, size, 678);
    let pixels = paper.pixels.make_mut_bytes();
    for y in 173..851 {
        for x in left..left + size {
            let i = ((y * w * 2 + x) * 4) as usize;
            let gray =
                (pixels[i] as u32 * 3 + pixels[i + 1] as u32 * 6 + pixels[i + 2] as u32) / 10;
            for c in 0..3 {
                pixels[i + c] = (STOCK[c] as u32 * (33 + gray * 86 / 100) / 255) as u8;
            }
        }
    }
    paper.pixels
}
