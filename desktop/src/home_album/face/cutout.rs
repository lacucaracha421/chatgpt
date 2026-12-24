//! Native version of cards/cutoutMetrics.ts. A separated subject is measured
//! on a small copy, framed inside the plate and given its own soft shadow.
use super::paint::{resample, Canvas, Color};
use super::{Pixels, CQ, H, HEAD, SPARE, W};

/// Subject bounds as fractions of the picture.
struct Bounds {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}
pub(super) struct Found {
    pub tint: Color,
    /// The head has clean room above it and may leave the frame.
    pub clear_head: bool,
    bounds: Bounds,
    /// How much of each side the subject touches: left, right, bottom.
    edges: [f32; 3],
}

/// `None` for a failed separation: the card then keeps the illustration.
pub(super) fn inspect(art: &Pixels) -> Option<Found> {
    let (iw, ih) = (art.width() as f32, art.height() as f32);
    let scale = (96. / iw.max(ih)).min(1.);
    let w = (iw * scale).round().max(1.) as u32;
    let h = (ih * scale).round().max(1.) as u32;
    let small = resample(art, (0., 0., iw, ih), w, h);
    let band = ((w.min(h) as f32 * 0.025).round() as u32).clamp(1, 3);
    let mut sides = [(0u32, 0u32); 4]; // left, right, bottom, top
    let mut count = 0;
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    let (mut vivid, mut plain, mut weight) = ([0.; 3], [0.; 3], 0.);
    for (i, cell) in small.cells().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let on = cell[3] > 0.5;
        for (side, at) in [x < band, x >= w - band, y >= h - band, y < band]
            .into_iter()
            .enumerate()
        {
            if at {
                sides[side].1 += 1;
                sides[side].0 += on as u32;
            }
        }
        if !on {
            continue;
        }
        count += 1;
        (x0, x1) = (x0.min(x), x1.max(x + 1));
        (y0, y1) = (y0.min(y), y1.max(y + 1));
        let c: Color = std::array::from_fn(|k| cell[k] / cell[3]);
        let high = c[0].max(c[1]).max(c[2]);
        let low = c[0].min(c[1]).min(c[2]);
        let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let sat = if high > 0. { (high - low) / high } else { 0. };
        // Vivid middle tones describe the character better than the average.
        let by = if sat > 0.16 && light > 0.14 && light < 0.86 {
            sat * sat * (1. - (light - 0.48).abs())
        } else {
            0.
        };
        weight += by;
        for k in 0..3 {
            vivid[k] += c[k] * by;
            plain[k] += c[k];
        }
    }
    let [left, right, bottom, top] = sides.map(|(on, all)| on as f32 / all.max(1) as f32);
    let coverage = count as f32 / (w * h) as f32;
    let blocked = [left, right, bottom, top]
        .iter()
        .filter(|v| **v > 0.65)
        .count();
    if !(0.05..=0.8).contains(&coverage)
        || blocked >= 3
        || (coverage > 0.68 && blocked >= 2 && top > 0.45)
    {
        return None;
    }
    let bounds = Bounds {
        left: x0 as f32 / w as f32,
        right: x1 as f32 / w as f32,
        top: y0 as f32 / h as f32,
        bottom: y1 as f32 / h as f32,
    };
    Some(Found {
        tint: if weight > 0.01 {
            vivid.map(|c| c / weight)
        } else {
            plain.map(|c| c / count as f32)
        },
        clear_head: top < 0.03 && bounds.top > 0.005,
        bounds,
        edges: [left, right, bottom],
    })
}

/// Where the whole picture goes on the plate: x, y and scale, in pixels.
fn frame(found: &Found, iw: f32, ih: f32, pop: bool) -> (f32, f32, f32) {
    let (w, h) = (W as f32, H as f32);
    let b = &found.bounds;
    let [left, right, bottom] = found.edges;
    let cover = (w / iw).max(h / ih);
    let loose = b.bottom - b.top < 0.72 && bottom < 0.05;
    let mut scale = cover;
    if loose {
        // Loose padding around a small figure: fit the figure, not the picture.
        let whole = left < 0.03 && right < 0.03;
        let tall = h * 0.9 / ((b.bottom - b.top).max(0.05) * ih);
        let wide = w * if whole { 0.98 } else { 1.12 } / ((b.right - b.left).max(0.05) * iw);
        let least = if whole { cover * 0.5 } else { cover };
        scale = tall.min(wide).clamp(least, cover * 1.45);
    }
    // A little spare picture lets the subject move without showing its cut.
    scale *= 1.03;
    let ground = h + 8.;
    let mut foot = ground - b.bottom * ih * scale;
    if loose {
        // A whole figure stands above the nameplate when there is room.
        let room = (foot + b.top * ih * scale - 0.04 * h).max(0.);
        foot -= room.min(17. * CQ) + (room - 17. * CQ).max(0.) * 0.4;
    }
    let mut head = foot + b.top * ih * scale;
    let above = if b.top <= 0.005 {
        -8. // Already cut at the top: keep that edge outside the frame.
    } else if pop && !loose {
        -6. * CQ
    } else {
        0.04 * h
    };
    if pop && !loose && head > above {
        // Grow from the lower edge until the head clears the frame.
        scale *= ((ground - above) / (ground - head)).clamp(1., 1.16);
        foot = ground - b.bottom * ih * scale;
        head = foot + b.top * ih * scale;
    }
    // A tall picture loses its lower part, never the head.
    foot += (above - head).max(0.);
    let mut x = w * 0.5 - (b.left + b.right) * 0.5 * iw * scale;
    // Keep a side that was already cut in the original outside the frame.
    if left > 0.03 {
        x = x.min(-8.);
    }
    if right > 0.03 {
        x = x.max(w + 8. - iw * scale);
    }
    if iw * scale >= w && !loose {
        x = x.clamp(w - iw * scale, 0.);
    }
    (x, foot, scale)
}

/// The framed subject on a canvas with `SPARE` around the plate and `HEAD` above.
pub(super) fn place(art: &Pixels, found: &Found, pop: bool) -> Canvas {
    let (iw, ih) = (art.width() as f32, art.height() as f32);
    let (x, y, scale) = frame(found, iw, ih, pop);
    let (w, h) = (W + 2 * SPARE, HEAD + H + SPARE);
    let left = (x + SPARE as f32).round() as i32;
    let top = (y + HEAD as f32).round() as i32;
    let subject = resample(
        art,
        (0., 0., iw, ih),
        (iw * scale).round().max(1.) as u32,
        (ih * scale).round().max(1.) as u32,
    );
    let mut layer = Canvas::new(w, h);
    layer.draw(&subject, left, top, |_, _| 1.);
    // Three box passes at a quarter size stand in for the 15 px blur.
    let (qw, qh) = ((w / 4) as usize, (h / 4) as usize);
    let mut soft = vec![0f32; qw * qh];
    for (i, cell) in layer.cells().enumerate() {
        let (px, py) = (i % w as usize / 4, i / w as usize / 4);
        if px < qw && py < qh {
            soft[py * qw + px] += cell[3] / 16.;
        }
    }
    for _ in 0..3 {
        for (stride, lines, length, step) in [(qw, qh, qw, 1), (1, qw, qh, qw)] {
            let mut line = vec![0f32; length];
            for n in 0..lines {
                for (i, v) in line.iter_mut().enumerate() {
                    *v = soft[n * stride + i * step];
                }
                for i in 0..length {
                    let (a, b) = (i.saturating_sub(3), (i + 3).min(length - 1));
                    soft[n * stride + i * step] = line[a..=b].iter().sum::<f32>() / 7.;
                }
            }
        }
    }
    let mut out = Canvas::new(w, h);
    let at = |x: usize, y: usize| soft[y.min(qh - 1) * qw + x.min(qw - 1)];
    let mut index = 0usize;
    out.shadow(|| {
        let (px, py) = (index % w as usize, index / w as usize);
        index += 1;
        let u = (px as f32 - 1.5).max(0.) / 4.;
        let v = (py as f32 - 1.5 - 1.8 * CQ).max(0.) / 4.;
        let (a, b, s, t) = (u as usize, v as usize, u.fract(), v.fract());
        0.48 * ((at(a, b) * (1. - s) + at(a + 1, b) * s) * (1. - t)
            + (at(a, b + 1) * (1. - s) + at(a + 1, b + 1) * s) * t)
    });
    out.draw(&layer, 0, 0, |_, _| 1.);
    out
}
