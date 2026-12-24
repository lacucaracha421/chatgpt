//! Native version of cards/TradingCard.tsx. The plate is the 630 x 880 print
//! size and `CQ` is one hundredth of its width, the unit used by cards.css.
//! Names, tier and serial stay live text in `album_face.slint`.
mod backdrop;
mod cutout;
mod paint;

use paint::{css_angle, css_radial, mix, ramp, rgb, Blend, Canvas, Color};
use slint::{Rgba8Pixel, SharedPixelBuffer};

pub(super) type Pixels = SharedPixelBuffer<Rgba8Pixel>;
const W: u32 = 630;
const H: u32 = 880;
const CQ: f32 = 6.3;
/// Room above the plate for a head that leaves the frame.
const HEAD: u32 = 52;
/// Spare subject around the plate, so parallax never uncovers its edge.
const SPARE: u32 = 16;
const RADIUS: f32 = 22.7;
/// The resting pointer of cards.css: light from the upper left.
const LIGHT: (f32, f32) = (0.3, 0.22);

pub(super) struct Face {
    /// Everything in one half-size picture with `HEAD` above the plate.
    pub flat: Pixels,
    pub plate: Pixels,
    /// The separated subject and the print in front of it.
    pub layers: Option<(Pixels, Pixels)>,
}

pub(super) fn rank(tier: &str) -> usize {
    ["n", "r", "sr", "ssr", "ur", "lr"]
        .iter()
        .position(|t| *t == tier)
        .unwrap_or(0)
}

/// A head-and-shoulders shape cut from a check picture, with clear room above.
pub(super) fn sample_cutout(art: &Pixels) -> Pixels {
    let mut out = art.clone();
    let (w, h) = (out.width(), out.height());
    for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
        let x = (i as u32 % w) as f32 / w as f32 - 0.5;
        let y = (i as u32 / w) as f32 / h as f32;
        let head = (x / 0.21).hypot((y - 0.27) / 0.2) < 1.;
        if !head && (y < 0.42 || x.abs() > 0.16 + (y - 0.42) * 0.45) {
            p.a = 0;
        }
    }
    out
}

/// Compose a card. `seed` keeps one backdrop for the same card everywhere.
pub(super) fn compose(
    tier: &str,
    art: Option<&Pixels>,
    cutout: Option<&Pixels>,
    seed: &str,
) -> Face {
    let rank = rank(tier);
    let inspected = cutout
        .filter(|_| rank >= 3)
        .and_then(|pixels| Some((pixels, cutout::inspect(pixels)?)));
    let mut plate = Canvas::new(W, H);
    let mut foil = None;
    if rank < 3 {
        matte(&mut plate, rank, art);
        foil = art.map(|art| ink(art, rank));
    } else if let Some((_, found)) = &inspected {
        let hash = seed.encode_utf16().fold(2166136261u32, |hash, unit| {
            (hash ^ unit as u32).wrapping_mul(16777619)
        });
        backdrop::paint(&mut plate, (hash as usize + rank) % 4, rank, found.tint);
    } else if let Some(art) = art {
        plate.cover(art, (0, 0, W, H));
        foil = Some(ink(art, rank));
    } else {
        plate.fill(1., |_, y| mix(rgb(0x23252e), rgb(0x121318), y / H as f32));
    }
    let area = if rank < 3 { window() } else { (0, 0, W, H) };
    if art.is_some() || inspected.is_some() {
        finish(&mut plate, rank, area, foil.as_deref());
    }
    if rank >= 3 {
        shade(&mut plate, 1.);
    }
    frame(&mut plate, rank);
    plate.round(RADIUS);
    let mut flat = Canvas::new(W, HEAD + H);
    flat.draw(&plate, 0, HEAD as i32, |_, _| 1.);
    let layers = inspected.map(|(pixels, found)| {
        let pop = rank >= 4 && found.clear_head;
        let mut subject = cutout::place(pixels, &found, pop);
        if !pop {
            subject.clear_above(HEAD);
        }
        flat.draw(&subject, -(SPARE as i32), 0, |x, y| {
            let y = y - HEAD as f32;
            if pop && y < RADIUS {
                1.
            } else {
                (paint::inside(x, y, W as f32, H as f32, RADIUS) + 0.5).clamp(0., 1.)
            }
        });
        // The nameplate stays readable. A subject inside the frame sits behind it.
        let mut front = Canvas::new(W, H);
        shade(&mut front, 0.8);
        if !pop {
            frame(&mut front, rank);
        }
        front.round(RADIUS);
        flat.draw(&front, 0, HEAD as i32, |_, _| 1.);
        (subject.pixels(), front.pixels())
    });
    Face {
        flat: flat.half().pixels(),
        plate: plate.pixels(),
        layers,
    }
}

/// The picture area of an N, R or SR card inside its matte.
fn window() -> (u32, u32, u32, u32) {
    (24, 24, W - 48, H - 24 - 138)
}

fn matte(plate: &mut Canvas, rank: usize, art: Option<&Pixels>) {
    let (angle, stops, line, alpha) = [
        (165., [0x252527, 0x1d1e20, 0x17181a], 0xddd8ca, 0.22),
        (155., [0x292e36, 0x1e232a, 0x171b22], 0xd0dcee, 0.36),
        (145., [0x252b44, 0x191d32, 0x121526], 0xb6c6ff, 0.46),
    ][rank];
    let stops = [
        (0., rgb(stops[0])),
        (0.55, rgb(stops[1])),
        (1., rgb(stops[2])),
    ];
    plate.fill(1., |x, y| {
        ramp(&stops, css_angle(angle, W as f32, H as f32, x, y))
    });
    let (x, y, w, h) = window();
    let (cx, cy) = (x as f32, y as f32);
    // A soft lift from the matte, then the keyline around the print.
    plate.over(|px, py| {
        let d = -paint::inside(px - cx, py - cy - 7., w as f32, h as f32, 6.);
        ([0.; 3], 0.32 * (1f32 - d / 16.).clamp(0., 1.))
    });
    plate.over(|px, py| {
        let d = -paint::inside(px - cx, py - cy, w as f32, h as f32, 6.);
        (rgb(line), alpha * (2f32 - d).clamp(0., 1.))
    });
    let mut print = Canvas::new(w, h);
    match art {
        Some(art) => print.cover(art, (0, 0, w, h)),
        None => print.fill(1., |_, _| rgb(0x121318)),
    }
    print.round(6.);
    plate.draw(&print, x as i32, y as i32, |_, _| 1.);
}

/// Bright ink catches foil. An ellipse over the usual face keeps it readable.
fn ink(art: &Pixels, rank: usize) -> Vec<f32> {
    let (x, y, w, h) = if rank < 3 { window() } else { (0, 0, W, H) };
    let mut small = Canvas::new(90, 126);
    small.cover(art, (0, 0, 90, 126));
    let mask: Vec<f32> = small
        .cells()
        .enumerate()
        .map(|(i, c)| {
            let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
            let v = ((light - 0.42f32) / 0.4).clamp(0., 1.);
            let (u, t) = ((i % 90) as f32 / 90., (i / 90) as f32 / 126.);
            let ellipse = ((u - 0.5) / 0.22).powi(2) + ((t - 0.27) / 0.24).powi(2);
            v * v * (3. - 2. * v) * ((ellipse - 0.6) / 0.8).clamp(0., 1.)
        })
        .collect();
    let at = |u: usize, v: usize| mask[v.min(125) * 90 + u.min(89)];
    let mut out = vec![0.; (W * H) as usize];
    for py in y..y + h {
        for px in x..x + w {
            let u = ((px - x) as f32 + 0.5) * 90. / w as f32 - 0.5;
            let v = ((py - y) as f32 + 0.5) * 126. / h as f32 - 0.5;
            let (u, v) = (u.max(0.), v.max(0.));
            let (a, b) = (u as usize, v as usize);
            let (s, t) = (u.fract(), v.fract());
            out[(py * W + px) as usize] = (at(a, b) * (1. - s) + at(a + 1, b) * s) * (1. - t)
                + (at(a, b + 1) * (1. - s) + at(a + 1, b + 1) * s) * t;
        }
    }
    out
}

/// Foil, etching and resting light. The moving light is drawn by Slint.
fn finish(plate: &mut Canvas, rank: usize, area: (u32, u32, u32, u32), foil: Option<&[f32]>) {
    let (left, top, w, h) = area;
    let (wf, hf) = (w as f32, h as f32);
    let within = |x: f32, y: f32| paint::inside(x - left as f32, y - top as f32, wf, hf, 6.) > 0.;
    let shine = |x: f32, y: f32| foil.map_or(1., |foil| foil[y as usize * W as usize + x as usize]);
    // An oversized gradient, shifted the way `background-position` shifts it.
    let band = |angle: f32, size: f32, x: f32, y: f32| {
        let (u, v) = (x - left as f32, y - top as f32);
        css_angle(
            angle,
            wf * size,
            hf * size,
            u + wf * (size - 1.) * LIGHT.0,
            v + hf * (size - 1.) * LIGHT.1,
        )
    };
    let rainbow = |colors: &[u32], t: f32, light: f32| -> Color {
        let n = colors.len() - 1;
        let stops: Vec<_> = colors
            .iter()
            .enumerate()
            .map(|(i, c)| (i as f32 / n as f32, rgb(*c)))
            .collect();
        ramp(&stops, t).map(|c| c * light)
    };
    let glow = |x: f32, y: f32| css_radial(LIGHT, wf, hf, x - left as f32, y - top as f32);
    match rank {
        0 => {
            // Uncoated paper: a little grain and no foil.
            let mut state = 4u32;
            plate.blend(Blend::Overlay, |_, _| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                ([(state >> 24) as f32 / 255.; 3], 0.07)
            });
        }
        1 => plate.blend(Blend::Dodge, |x, y| {
            if !within(x, y) {
                return ([0.; 3], 0.);
            }
            let t = band(35., 2.4, x, y);
            let a = [
                (0.22, 0.),
                (0.45, 0.65),
                (0.5, 0.85),
                (0.56, 0.55),
                (0.76, 0.),
            ];
            (rgb(0xcfe3ff), paint::level(&a, t) * 0.34 * shine(x, y))
        }),
        2 => plate.blend(Blend::Dodge, |x, y| {
            if !within(x, y) {
                return ([0.; 3], 0.);
            }
            let t = band(118., 2.6, x, y);
            let colors = [0xff9ac8, 0xffe79a, 0x9affd2, 0x9ad0ff, 0xd0a8ff];
            let a = paint::level(&[(0.18, 0.), (0.32, 1.), (0.64, 1.), (0.78, 0.)], t);
            let color = rainbow(&colors, ((t - 0.32) / 0.32).clamp(0., 1.), 0.78);
            (color, a * 0.445 * shine(x, y))
        }),
        4 => plate.blend(Blend::SoftLight, |x, y| {
            let t = glow(x, y);
            let a = paint::level(&[(0., 0.95), (0.38, 0.35), (0.7, 0.)], t);
            let color = mix(rgb(0xffe8a5), rgb(0xf5be55), t / 0.38);
            (color, a * 0.38 * shine(x, y))
        }),
        _ => plate.blend(Blend::Dodge, |x, y| {
            let (colors, size, alpha, light) = if rank == 3 {
                (
                    [0xffb3d0, 0xffe6a8, 0xb3f5d8, 0xb0d4ff, 0xd6c2ff, 0xffb3d0],
                    2.2,
                    0.28,
                    0.62,
                )
            } else {
                (
                    [0xffd6a8, 0xfff3c0, 0xd8f5d0, 0xc8dcff, 0xf0d0ff, 0xffd6a8],
                    2.4,
                    0.36,
                    0.66,
                )
            };
            (
                rainbow(&colors, band(35., size, x, y), light),
                alpha * shine(x, y),
            )
        }),
    }
    if rank >= 3 {
        let strength = [0.49, 0.66, 0.68][rank - 3];
        plate.blend(Blend::Overlay, |x, y| {
            let line = |v: f32, width: f32| {
                let d = ((v + 3.75).rem_euclid(7.5) - 3.75).abs() * std::f32::consts::FRAC_1_SQRT_2;
                (width * 0.5 + 0.5 - d).clamp(0., 1.) * width.min(1.)
            };
            let hatch = line(x + y, 0.69).max(line(x - y, 0.31) * 0.55);
            let t = glow(x, y);
            let a = paint::level(&[(0., 1.), (0.32, 0.42), (0.66, 0.12)], t);
            let color = mix(rgb(0xfff8e0), rgb(0xffe096), t / 0.32);
            (color, a * hatch * strength * shine(x, y))
        });
    }
    let light = if rank == 0 { 0.135 } else { 0.38 };
    plate.blend(Blend::SoftLight, |x, y| {
        let t = css_radial(LIGHT, W as f32, H as f32, x, y);
        let a = paint::level(&[(0., 0.62), (0.26, 0.18), (0.56, 0.)], t);
        ([1.; 3], a * light)
    });
}

/// Darken the lower part behind the nameplate.
fn shade(canvas: &mut Canvas, strength: f32) {
    let height = 46. * CQ;
    canvas.over(|_, y| {
        let t = (y - H as f32 + height) / height;
        let a = paint::level(&[(0., 0.), (0.34, 0.22), (0.76, 0.78), (1., 0.92)], t);
        (rgb(0x080910), a * strength)
    });
}

fn frame(plate: &mut Canvas, rank: usize) {
    let (color, alpha, width, halo, spread) = [
        (0xffffff, 0.14, 0.16, 0., 0.),
        (0xd4e2f5, 0.46, 0.24, 0.04, 1.2),
        (0xb6caff, 0.66, 0.32, 0.08, 1.5),
        (0xf4e1b8, 0.48, 0.24, 0., 0.),
        (0xf5cc6c, 0.85, 0.48, 0.14, 1.7),
        (0xfcde8a, 0.95, 0.64, 0.18, 2.),
    ][rank];
    plate.over(|x, y| {
        let d = paint::inside(x, y, W as f32, H as f32, RADIUS);
        let edge = |w: f32| (w * CQ + 0.5 - d).clamp(0., 1.);
        (rgb(color), (edge(width) * alpha).max(edge(spread) * halo))
    });
    if rank < 4 {
        return;
    }
    // One double keyline for UR, a full filigree with a jewel for LR.
    let color = rgb(if rank == 5 { 0xffe396 } else { 0xecc15c });
    plate.over(|x, y| {
        let d = paint::inside(x - 20., y - 20., 590., 840., 14.).abs();
        let (w, a): (f32, f32) = if rank == 5 { (1.6, 0.72) } else { (1.2, 0.45) };
        (color, a * (w * 0.5 + 0.5 - d).clamp(0., 1.))
    });
    let corner = |x: f32, y: f32| {
        // Fold all four corners onto the top left one.
        (x.min(W as f32 - x), y.min(H as f32 - y))
    };
    plate.over(|x, y| {
        let (u, v) = corner(x, y);
        let a = if rank == 4 {
            let long = |along: f32, across: f32| {
                (1.6 - (across - 20.).abs()).clamp(0., 1.)
                    * (62.5 - along).clamp(0., 1.)
                    * (along - 18.5).clamp(0., 1.)
            };
            long(u, v).max(long(v, u))
        } else {
            // A wide arc between (20, 90) and (90, 20).
            let d = ((u - 90.).hypot(v - 90.) - 70.).abs();
            let on = u < 90. && v < 90.;
            let jewel = (10. - (x - 315.).abs() / 0.7 - (y - 20.).abs()).clamp(0., 1.);
            jewel.max(if on { (1.7 - d).clamp(0., 1.) } else { 0. })
        };
        (color, a)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figure(w: u32, h: u32, on: impl Fn(f32, f32) -> bool) -> Pixels {
        let mut out = Pixels::new(w, h);
        for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            let a = on(x as f32 / w as f32, y as f32 / h as f32);
            *p = Rgba8Pixel::new(200, 90, 60, if a { 255 } else { 0 });
        }
        out
    }

    #[test]
    fn only_a_separated_subject_leaves_the_frame() {
        let art = figure(420, 600, |_, _| true);
        let body = figure(420, 600, |x, y| y > 0.08 && (x - 0.5).abs() < 0.28);
        let head = |face: &Face| {
            face.flat.as_slice()[..(face.flat.width() * HEAD / 2) as usize]
                .iter()
                .any(|p| p.a > 200)
        };
        let ur = compose("ur", Some(&art), Some(&body), "a:ur");
        assert!(ur.layers.is_some() && head(&ur));
        let ssr = compose("ssr", Some(&art), Some(&body), "a:ssr");
        assert!(ssr.layers.is_some() && !head(&ssr));
        // A failed separation and lower tiers keep the whole illustration.
        for (tier, cut) in [("ur", &art), ("sr", &body)] {
            let face = compose(tier, Some(&art), Some(cut), "a");
            assert!(face.layers.is_none() && !head(&face), "{tier}");
        }
    }
}
