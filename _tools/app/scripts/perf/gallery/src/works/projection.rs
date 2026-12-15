//! Rasterize a closed case once, off the UI thread. The stage and the
//! floor shadow stay separate so the original cover can still be enlarged.
use super::Pixels;

pub(super) fn project(cover: &Pixels, nintendo: bool, detail: bool) -> Pixels {
    let (sw, sh) = (cover.width() as usize, cover.height() as usize);
    if sw == 0 || sh == 0 {
        return cover.clone();
    }
    // Projected proportions at the two PC viewing distances. The insert's
    // top edge is level while its lower edge recedes towards the right.
    let (height, spine, scale, far) = if detail {
        (960, 0.025, 0.96, 0.94)
    } else {
        (320, 0.043, 0.84, 0.86)
    };
    let h = height as f32;
    let depth = (h * spine).round();
    let width = (depth + h * scale * (sw as f32 / sh as f32).clamp(0.4, 1.4)).round() as usize;
    let rim = h * 0.006;
    let plastic = if nintendo {
        [217., 21., 35.]
    } else {
        [24., 29., 38.]
    };
    let mut case = Pixels::new(width as u32, height);
    let src = cover.as_bytes();
    let out = case.make_mut_bytes();

    for x in 0..width {
        let px = x as f32 + 0.5;
        let side = px < depth;
        let t = ((px - depth) / (width as f32 - depth)).max(0.);
        let column = 1. - (1. - far) * t;
        let bevel = (1. - px / depth).max(0.);
        let top = h * 0.014 * bevel;
        let bottom = h * (column - 0.025 * bevel);
        // Inverse perspective. Linear screen coordinates would stretch the
        // left and right parts of printed lettering by different amounts.
        let u = (far * t / column * sw as f32 - 0.5).clamp(0., (sw - 1) as f32);
        let left = u as usize;
        let right = (left + 1).min(sw - 1);
        let fx = u - left as f32;
        let seam = (1. - ((t - 0.066) / 0.013).abs()).max(0.) * 15.;
        let light = seam + (1. - 5. * t).max(0.) * 8.;
        let edge = (1. - (bevel - 0.74).abs() * 6.).max(0.) * 42.;
        for y in top.floor() as usize..bottom.ceil() as usize {
            let py = y as f32 + 0.5;
            let pixel = &mut out[(y * width + x) * 4..][..4];
            let distance = (py - top).min(bottom - py);
            pixel[3] = ((distance + 0.5).clamp(0., 1.) * 255.) as u8;
            if side || distance < rim || width as f32 - px < rim {
                for c in 0..3 {
                    pixel[c] = (plastic[c] * (1. - 0.27 * bevel) + edge) as u8;
                }
                continue;
            }
            let v = ((py - rim) * sh as f32 / (bottom - 2. * rim) - 0.5).clamp(0., (sh - 1) as f32);
            let a = v as usize;
            let b = (a + 1).min(sh - 1);
            let horizontal = |row: usize, channel: usize| {
                let l = src[4 * (row * sw + left) + channel] as f32;
                let r = src[4 * (row * sw + right) + channel] as f32;
                l + fx * (r - l)
            };
            let sample = |channel| {
                let l = horizontal(a, channel);
                l + (v - a as f32) * (horizontal(b, channel) - l)
            };
            let alpha = sample(3) / 255.;
            for c in 0..3 {
                pixel[c] = (plastic[c] + alpha * (sample(c) - plastic[c]) + light) as u8;
            }
        }
    }
    case
}
