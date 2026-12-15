//! Static shelf and interactive detail projections run off the UI thread.
//! The stage and floor shadow stay separate from the cover.
use super::Pixels;

pub(super) fn shelf_case(cover: &Pixels, nintendo: bool) -> Pixels {
    let (sw, sh) = (cover.width() as usize, cover.height() as usize);
    if sw == 0 || sh == 0 {
        return cover.clone();
    }
    // On the shelf the top edge is level and the bottom recedes to the right.
    let (height, spine, scale, far) = (320, 0.043, 0.84, 0.86);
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

// A right-bound paperback shows paper on the left and the binding on the
// right. On a plastic case the opening seam is opposite its left hinge.
fn edge_color(manga: bool, right: bool, shell: [f32; 3], depth: f32, light: f32) -> [u8; 3] {
    let edge = depth.min(1. - depth);
    let bevel = (1. - (edge - 0.06).abs() * 16.).max(0.);
    if manga && !right {
        if edge < 0.045 {
            return [153, 151, 142];
        }
        let folds = 4. * (depth * 55.).sin() + 2. * (depth * 25.).sin();
        let shade = light * (0.82 + 0.18 * (edge * 6.).min(1.));
        return [210., 207., 196.].map(|v| ((v + folds) * shade) as u8);
    }
    let seam = if !manga && right {
        (1. - (depth - 0.5).abs() * 13.).max(0.)
    } else {
        0.
    };
    let shine = if manga { 10. } else { 32. };
    shell.map(|v| {
        let lit = v * light * (0.74 + edge * 0.52) + shine * bevel;
        (lit * (1. - 0.8 * seam)) as u8
    })
}

/// Render one yaw of the selected book or game. All dimensions are in
/// cover heights. The camera is level, so the verticals stay parallel and
/// a single projected cross section describes every column of the object.
pub(super) fn turn(cover: &Pixels, manga: bool, nintendo: bool, angle: f32) -> Pixels {
    let (sw, sh) = (cover.width() as usize, cover.height() as usize);
    if sw == 0 || sh == 0 || angle == 0. {
        return cover.clone();
    }
    let ratio = sw as f32 / sh as f32;
    let h = (720. / ratio.max(1.)).min(sh as f32).round().max(1.);
    let right = angle < 0.;
    let (sin, cos) = angle.abs().min(58.).to_radians().sin_cos();
    let half = ratio * 0.5;
    let thickness = if manga { 0.076 } else { 0.08 };
    let camera = 2.85 * ratio.max(1.);
    let near = camera - half * sin - thickness * 0.5 * cos;
    // Mirror the geometry for negative yaw, but never the printed texture.
    // Normalize by the nearest corner so the visible height stays constant.
    let corner = |x: f32, z: f32| {
        let scale = near / (camera + x * sin - z * cos);
        (h * scale * (x * cos + z * sin), scale)
    };
    let (front, _) = corner(-half, thickness * 0.5);
    let (far, front_scale) = corner(half, thickness * 0.5);
    let (back, side_scale) = corner(-half, -thickness * 0.5);
    let start = back.min(front);
    let width = (far - start).ceil().max(1.) as usize;
    let shell = if manga {
        [59., 64., 64.]
    } else if nintendo {
        [217., 21., 35.]
    } else {
        [24., 29., 38.]
    };
    let rim = if manga {
        0.
    } else {
        0.006 * sin.min(0.15) / 0.15
    };
    let src = cover.as_bytes();
    let mut result = Pixels::new(width as u32, h as u32);
    let dst = result.make_mut_bytes();
    for col in 0..width {
        let x = if right { width - 1 - col } else { col };
        let px = (start + col as f32 + 0.5).min(far);
        let side = px < front;
        let (t, end_scale) = if side {
            ((front - px) / (front - back), side_scale)
        } else {
            ((px - front) / (far - front), front_scale)
        };
        // Interpolate 1/z and u/z in screen space, then recover u. This
        // keeps lettering and the seam registered through the whole turn.
        let scale = 1. - t * (1. - end_scale);
        let u = t * end_scale / scale;
        let span = h * scale;
        let top = (h - span) * 0.5;
        let bottom = h - top;
        if side {
            let edge = edge_color(manga, right, shell, u, 0.68 + 0.32 * sin);
            let paper = manga && !right && (0.045..=0.955).contains(&u);
            let inset = if paper { span * 0.007 } else { 0. };
            for y in top.floor() as usize..bottom.ceil() as usize {
                let py = y as f32 + 0.5;
                let distance = (py - top).min(bottom - py) - inset;
                let at = (y * width + x) * 4;
                dst[at..at + 3].copy_from_slice(&edge);
                dst[at + 3] = ((distance + 0.5).clamp(0., 1.) * 255.) as u8;
            }
            continue;
        }
        let u = if right { 1. - u } else { u };
        let inset = rim / ratio;
        let border = u.min(1. - u) < inset;
        let face = (u - inset) / (1. - 2. * inset).max(0.001);
        let sx = (face * sw as f32 - 0.5).clamp(0., (sw - 1) as f32);
        let left = sx as usize;
        let next = (left + 1).min(sw - 1);
        let fx = sx - left as f32;
        let groove = if manga { 1. - u } else { u };
        let crease = (1. - (groove - 0.05).abs() * 80.).max(0.);
        let sheen = (1. - (u - 0.5 + angle / 55.).abs() * 3.).max(0.);
        let highlight = sin * (sheen * 16. - crease * 24.);
        let step = sh as f32 / (span * (1. - 2. * rim));
        for y in top.floor() as usize..bottom.ceil() as usize {
            let py = y as f32 + 0.5;
            let distance = (py - top).min(bottom - py);
            let at = (y * width + x) * 4;
            let pixel = &mut dst[at..at + 4];
            pixel[3] = ((distance + 0.5).clamp(0., 1.) * 255.) as u8;
            if border || distance < span * rim {
                pixel[..3].copy_from_slice(&shell.map(|v| v as u8));
            } else {
                let sy = ((py - top - span * rim) * step - 0.5).clamp(0., (sh - 1) as f32);
                let row = sy as usize;
                let fy = sy - row as f32;
                let sample = |c: usize| {
                    let horizontal = |y: usize| {
                        let a = src[4 * (y * sw + left) + c] as f32;
                        let b = src[4 * (y * sw + next) + c] as f32;
                        a + fx * (b - a)
                    };
                    let a = horizontal(row);
                    a + fy * (horizontal((row + 1).min(sh - 1)) - a)
                };
                let alpha = sample(3) / 255.;
                for c in 0..3 {
                    let ink = sample(c) * (0.88 + 0.12 * cos) + highlight;
                    pixel[c] = (shell[c] + alpha * (ink - shell[c])) as u8;
                }
            }
        }
    }
    result
}
