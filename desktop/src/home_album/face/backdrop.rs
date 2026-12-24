//! Native version of cards/backgrounds.ts: four painted backdrops in the
//! subject's own color, quiet behind the face and the nameplate.
use super::paint::{level, mix, ramp, rgb, Blend, Canvas, Color};
use super::{H, W};
use swash::zeno::{Cap, Command, Fill, PathBuilder, Stroke, Vector};

/// The original canvas is 600 x 840.
const S: f32 = 1.05;
struct Palette {
    tint: Color,
    dark: Color,
    light: Color,
    accent: Color,
}
struct Random(u32);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f32 / 4294967296.
    }
}

fn p(x: f32, y: f32) -> Vector {
    Vector::new(x * S, y * S)
}
fn line(points: &[(f32, f32)]) -> Vec<Command> {
    let mut path = vec![];
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(p(*x, *y));
        } else {
            path.line_to(p(*x, *y));
        }
    }
    path
}
fn polygon(points: &[(f32, f32)]) -> Vec<Command> {
    let mut path = line(points);
    path.close();
    path
}
fn arc(x: f32, y: f32, r: f32, from: f32, to: f32) -> Vec<Command> {
    let steps = ((to - from).abs() * r.sqrt() * 2.).ceil().max(8.) as usize;
    let points: Vec<_> = (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            (x + a.cos() * r, y + a.sin() * r)
        })
        .collect();
    line(&points)
}
fn stroke<'a>(width: f32) -> Stroke<'a> {
    let mut stroke = Stroke::new(width * S);
    stroke.cap(Cap::Butt);
    stroke
}
/// A linear gradient between two points of the original canvas.
fn blend(a: (f32, f32), b: (f32, f32), stops: Vec<(f32, Color)>) -> impl Fn(f32, f32) -> Color {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    move |x, y| {
        let t = ((x / S - a.0) * dx + (y / S - a.1) * dy) / length;
        ramp(&stops, t.clamp(0., 1.))
    }
}

pub(super) fn paint(plate: &mut Canvas, kind: usize, rank: usize, tint: Color) {
    let r = rank as f32;
    let palette = Palette {
        tint,
        dark: mix(tint, rgb(0x171722), 0.78),
        light: mix(tint, rgb(0xfff6e9), 0.66 + r * 0.035),
        accent: mix(
            tint,
            rgb(if rank >= 4 { 0xefcf94 } else { 0xc5bddb }),
            0.35 + r * 0.045,
        ),
    };
    let base = blend(
        (0., 0.),
        (600., 840.),
        vec![
            (0., mix(palette.dark, tint, 0.15 + r * 0.012)),
            (0.46, palette.dark),
            (1., mix(palette.dark, rgb(0x11131c), 0.36)),
        ],
    );
    plate.fill(1., base);
    let mut detail = Canvas::new(W, H);
    let painters: [(fn(&mut Canvas, &mut Random, &Palette), u32); 4] = [
        (digital, 104729),
        (ribbon, 130363),
        (ornament, 155921),
        (aurora, 196613),
    ];
    let (painter, seed) = painters[kind % 4];
    painter(&mut detail, &mut Random(seed), &palette);
    detail.erase(|x, y| {
        let (x, y) = (x / S, y / S);
        let face = ((x - 315.) / 195.).hypot((y - 210.) / 215.);
        let foot = [(0., 0.), (0.195, 0.88), (0.45, 0.95), (1., 0.98)];
        let keep = 1. - level(&[(0., 0.97), (0.8, 0.95), (1., 0.)], face);
        1. - keep * (1. - level(&foot, (y - 505.) / 335.))
    });
    let strength = [0.30, 0.42, 0.55, 0.69, 0.84, 1.][rank];
    plate.draw(&detail, 0, 0, |_, _| strength);
    // More contrast, a pool of light behind the head, then a vignette.
    let copy: Vec<Color> = plate.cells().map(|c| [c[0], c[1], c[2]]).collect();
    let mut cells = copy.into_iter();
    plate.blend(Blend::Overlay, |_, _| {
        (cells.next().unwrap_or_default(), 0.9)
    });
    let (w, h) = (W as f32, H as f32);
    plate.blend(Blend::Screen, |x, y| {
        let t = (x - w * 0.5).hypot(y - h * 0.34) / (w * 0.62);
        let color = mix(rgb(0xfff8ec), tint, t / 0.35);
        (color, level(&[(0., 0.42), (0.35, 0.55), (1., 0.)], t))
    });
    plate.blend(Blend::Multiply, |x, y| {
        let t = ((x - w * 0.5).hypot(y - h * 0.45) - w * 0.35) / (w * 0.6);
        (mix([1.; 3], rgb(0x281e32), t), 1.)
    });
}

fn digital(c: &mut Canvas, r: &mut Random, q: &Palette) {
    let solid = |color: Color| move |_: f32, _: f32| color;
    for i in 0..14 {
        let x = if i % 2 == 1 {
            445. + r.next() * 110.
        } else {
            -65. + r.next() * 155.
        };
        let y = -40. + r.next() * 640.;
        let (w, h) = (48. + r.next() * 116., 45. + r.next() * 135.);
        let alpha = 0.10 + r.next() * 0.14;
        let plate = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        c.path(
            &polygon(&plate),
            Fill::NonZero,
            alpha,
            blend(
                (x, y),
                (x + w, y + h),
                vec![(0., q.light), (0.45, q.tint), (1., q.dark)],
            ),
        );
        let outline = plate.map(|(x, y)| (x + 8., y - 9.));
        c.path(&polygon(&outline), stroke(0.8), 0.2, solid(q.light));
    }
    for i in 0..23 {
        let right = i % 2 == 1;
        let x = if right {
            458. + r.next() * 116.
        } else {
            14. + r.next() * 128.
        };
        let y = 12. + r.next() * 575.;
        let end = y + 35. + r.next() * 100.;
        let dx = (16. + r.next() * 43.) * if right { -1. } else { 1. };
        let alpha = 0.20 + r.next() * 0.18;
        let turn = dx.abs();
        c.path(
            &line(&[
                (x, y),
                (x, y + 22.),
                (x + dx, y + 22. + turn),
                (x + dx, end + turn),
            ]),
            stroke(if i % 5 == 0 { 1.3 } else { 0.7 }),
            alpha,
            solid(if i % 4 == 0 { q.accent } else { q.light }),
        );
        square(c, x + dx - 2., end + turn - 2., 4., alpha, q.light);
    }
    for i in 0..25 {
        let x = if i % 2 == 1 {
            462. + r.next() * 130.
        } else {
            r.next() * 160.
        };
        let (y, size) = (r.next() * 710., 2. + r.next() * 7.);
        let alpha = 0.14 + r.next() * 0.28;
        let color = if i % 3 == 0 { q.accent } else { q.light };
        square(c, x, y, size, alpha, color);
    }
}
fn square(c: &mut Canvas, x: f32, y: f32, size: f32, alpha: f32, color: Color) {
    let points = [(x, y), (x + size, y), (x + size, y + size), (x, y + size)];
    c.path(&polygon(&points), Fill::NonZero, alpha, |_, _| color);
}

fn ribbon(c: &mut Canvas, r: &mut Random, q: &Palette) {
    for i in 0..5 {
        let y = -285. + i as f32 * 188. + r.next() * 24.;
        let width = 54. + r.next() * 48.;
        let mut edge = vec![];
        edge.move_to(p(-110., y + 245.));
        edge.curve_to(p(125., y + 142.), p(355., y + 38.), p(710., y - 130.));
        let mut band = edge.clone();
        band.line_to(p(710., y - 130. + width));
        band.curve_to(
            p(350., y + 45. + width),
            p(115., y + 150. + width),
            p(-110., y + 245. + width),
        );
        band.close();
        c.path(
            &band,
            Fill::NonZero,
            0.32,
            blend(
                (0., y + 240.),
                (280., y + 75.),
                vec![
                    (0., q.dark),
                    (0.28, q.tint),
                    (0.47, q.light),
                    (0.53, q.tint),
                    (0.80, q.accent),
                    (1., q.dark),
                ],
            ),
        );
        c.path(&edge, stroke(0.9), 0.42, |_, _| q.light);
    }
    for i in 0..16 {
        let x = if i % 2 == 1 {
            475. + r.next() * 135.
        } else {
            -20. + r.next() * 155.
        };
        let (y, size) = (20. + r.next() * 615., 9. + r.next() * 26.);
        let shard = [
            (x, y),
            (x + size * 1.5, y - size * 0.55),
            (x + size, y + size),
            (x - size * 0.4, y + size * 1.2),
        ];
        c.path(
            &polygon(&shard),
            Fill::NonZero,
            0.12 + r.next() * 0.16,
            blend(
                (x, y),
                (x + size, y + size),
                vec![(0., q.light), (0.45, q.tint), (1., q.dark)],
            ),
        );
    }
}

fn ornament(c: &mut Canvas, r: &mut Random, q: &Palette) {
    use std::f32::consts::PI;
    let (cx, cy) = (38., 297.);
    for radius in [176., 187., 213., 239., 245.] {
        let main = radius == 213.;
        c.path(
            &arc(cx, cy, radius, -0.92, PI * 1.65),
            stroke(if main { 2. } else { 0.8 }),
            if main { 0.28 } else { 0.2 },
            |_, _| q.light,
        );
    }
    for i in 0..24 {
        let (sin, cos) = (i as f32 * PI / 12.).sin_cos();
        let at = |x: f32, y: f32| (cx + x * cos - y * sin, cy + x * sin + y * cos);
        let v = |x: f32, y: f32| {
            let (x, y) = at(x, y);
            p(x, y)
        };
        let mut petal = vec![];
        petal.move_to(v(170., 0.));
        petal.curve_to(v(198., -32.), v(235., -22.), v(223., 0.));
        petal.curve_to(v(235., 22.), v(198., 32.), v(170., 0.));
        petal.move_to(v(187., 0.));
        petal.quad_to(v(221., -14.), v(233., 0.));
        c.path(&petal, stroke(0.85), 0.3, |_, _| q.light);
        let gem = [at(239., 0.), at(245., -4.), at(251., 0.), at(245., 4.)];
        c.path(&polygon(&gem), Fill::NonZero, 0.26, |_, _| q.accent);
    }
    for i in 0..4 {
        c.path(
            &arc(622., 75., 67. + i as f32 * 25., 0.25, 2.65),
            stroke(1.),
            0.18,
            |_, _| q.accent,
        );
    }
    for i in 0..18 {
        let x = if i % 2 == 1 {
            468. + r.next() * 140.
        } else {
            -12. + r.next() * 145.
        };
        let (y, size) = (15. + r.next() * 670., 8. + r.next() * 15.);
        let (sin, cos) = (r.next() * PI).sin_cos();
        let at = |u: f32, v: f32| {
            let (u, v) = (u * size, v * size);
            (x + u * cos - v * sin, y + u * sin + v * cos)
        };
        let v = |a: f32, b: f32| {
            let (x, y) = at(a, b);
            p(x, y)
        };
        let mut petal = vec![];
        petal.move_to(v(0., -1.));
        petal.curve_to(v(1., -0.2), v(0.55, 0.8), v(0., 1.));
        petal.curve_to(v(-0.6, 0.5), v(-0.6, -0.6), v(0., -1.));
        petal.close();
        c.path(
            &petal,
            Fill::NonZero,
            0.21 + r.next() * 0.13,
            blend(at(0., -1.), at(0., 1.), vec![(0., q.light), (1., q.tint)]),
        );
    }
}

fn aurora(c: &mut Canvas, r: &mut Random, q: &Palette) {
    let colors = [
        q.tint,
        mix(q.tint, rgb(0x80d6ce), 0.48),
        mix(q.tint, rgb(0xbca7ed), 0.44),
    ];
    for i in 0..4 {
        let x = -110. + i as f32 * 180.;
        let bend = r.next() * 45.;
        let mut veil = vec![];
        veil.move_to(p(x, -90.));
        veil.curve_to(
            p(x + 245., 65.),
            p(x - 130. - bend, 313.),
            p(x + 110., 566.),
        );
        veil.curve_to(p(x + 140., 630.), p(x + 240., 690.), p(x + 270., 750.));
        veil.line_to(p(x + 360., 750.));
        veil.curve_to(p(x + 315., 628.), p(x + 185., 580.), p(x + 175., 520.));
        veil.curve_to(p(x - 20., 300.), p(x + 335., 80.), p(x + 110., -90.));
        veil.close();
        c.path(
            &veil,
            Fill::NonZero,
            0.34,
            blend(
                (x, 60.),
                (x + 225., 430.),
                vec![
                    (0., colors[i % 3]),
                    (0.37, q.light),
                    (0.51, colors[(i + 1) % 3]),
                    (1., q.dark),
                ],
            ),
        );
    }
    let stars: Vec<(f32, f32, f32)> = (0..33)
        .map(|i| {
            let x = if i % 2 == 1 {
                454. + r.next() * 132.
            } else {
                14. + r.next() * 156.
            };
            (x, 18. + r.next() * 590., 0.7 + r.next() * 1.5)
        })
        .collect();
    for chain in [
        &[0, 4, 8, 12][..],
        &[3, 7, 11],
        &[18, 22, 26],
        &[21, 25, 29],
    ] {
        let points: Vec<_> = chain.iter().map(|i| (stars[*i].0, stars[*i].1)).collect();
        c.path(&line(&points), stroke(0.65), 0.2, |_, _| q.light);
    }
    for (i, (x, y, size)) in stars.into_iter().enumerate() {
        c.path(
            &arc(x, y, size, 0., std::f32::consts::TAU),
            Fill::NonZero,
            0.38 + size * 0.12,
            |_, _| if i % 5 == 0 { q.accent } else { q.light },
        );
        if i % 9 == 0 {
            for (dx, dy) in [(5., 0.), (0., 5.)] {
                c.path(
                    &line(&[(x - dx, y - dy), (x + dx, y + dy)]),
                    stroke(0.7),
                    0.34,
                    |_, _| q.light,
                );
            }
        }
    }
}
