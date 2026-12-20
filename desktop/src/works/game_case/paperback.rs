//! Right-bound B6 paperback. Each section spans the flexible jacket,
// trimmed paper block and title leaf, in units of book height.
use super::{Camera, Frame, Joint, Pixels, Rotation, Surface, Vertex};
use std::f32::consts::PI;

type Point = [f32; 2];
#[derive(Clone, Copy)]
struct Section {
    outside: Point,
    inside: Point,
    t: f32,
}

fn section(t: f32, front: bool, w: f32, d: f32, open: f32) -> Section {
    let sign = if front { 1. } else { -1. };
    let turn = open * PI * 0.94;
    let (s, c) = if front { turn.sin_cos() } else { (0., 1.) };
    let (hs, hc) = (turn * 0.5).sin_cos();
    let along = |u: f32, h: f32| [-c * u + s * h, s * u + c * h];
    let a = t * w;
    let curve = (PI * t).sin().max(0.);
    // The two folded edges follow the ends of the rotating spine.
    let edge = along(a, -sign * (curve * 0.002 + open * curve * 0.014));
    let flex = 1. - (-a * 14.).exp();
    let outside = [
        sign * d * (hs + (s - hs) * flex) + edge[0],
        sign * d * (hc + (c - hc) * flex) + edge[1],
    ];
    let bow = open * (0.048 * curve.sqrt() + 0.012 * curve);
    let leaf = along(a * 0.983, -sign * bow);
    let inside = [leaf[0], leaf[1] + open * d * 0.28 * (1. - t)];
    Section { outside, inside, t }
}

pub(crate) fn draw(
    cover: &Pixels,
    spine: &Pixels,
    back: Option<&Pixels>,
    spread: Option<&Pixels>,
    rotation: Rotation,
    resolution: u32,
    opening: f32,
) -> Pixels {
    let w = (cover.width() as f32 / cover.height() as f32).clamp(0.18, 2.5);
    let d = (spine.width() as f32 / spine.height() as f32).clamp(0.042, 0.15) * 0.5;
    let height = (resolution as f32 / w.max(1.)) as u32;
    let open = opening.clamp(0., 1.);
    // Use the same sections for the silhouette and the texture. Keep both
    // covers on screen even when the front is upright during the opening.
    let sides = [false, true].map(|front| {
        let mut strips = Vec::with_capacity(40);
        for i in 0..=36 {
            let t = 0.5 - 0.5 * (PI * i as f32 / 36.).cos();
            strips.push(section(t, front, w, d, open));
        }
        strips
    });
    // Track the book's center while it opens, in book coordinates. A drag
    // must not move this pivot or refit the book to its projected silhouette.
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    for strip in sides.iter().flatten() {
        for p in [strip.outside, strip.inside] {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
    }
    let center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
    let camera = Camera::new(
        rotation,
        Joint::new(0., 0., 0., 0.),
        center,
        8. * w.max(1.) + 4. * open,
    );
    let mut radius = [0_f32; 2];
    for strip in sides.iter().flatten() {
        for [x, z] in [strip.outside, strip.inside] {
            for y in [-0.5, 0.5] {
                let p = camera.point([x, y, z], [0., 0., 1.], 1.);
                radius[0] = radius[0].max(p.x.abs());
                radius[1] = radius[1].max(p.y.abs());
            }
        }
    }
    let mut frame = Frame::framed(camera, height, radius, [249., 246., 237.]);

    let end = sides[0][0].outside;
    let start = sides[1][0].outside;
    let edge = |u: f32| {
        let swell = 0.003 * (PI * u).sin();
        let (s, c) = (open * PI * 0.47).sin_cos();
        [
            start[0] + (end[0] - start[0]) * u + c * swell,
            start[1] + (end[1] - start[1]) * u - s * swell,
        ]
    };
    for i in 0..12 {
        let u = i as f32 / 12.;
        let v = (i + 1) as f32 / 12.;
        frame.book_panel(
            edge(u),
            edge(v),
            u,
            v,
            0.5,
            spine,
            |x| 0.87 + 0.13 * (x * PI).sin(),
            0.024,
        );
    }
    for (side, strips) in sides.iter().enumerate() {
        let front = side == 1;
        let cover_art = if front { Some(cover) } else { back };
        let uv = |t: f32| if front { 1. - t } else { t };
        for pair in strips.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if let Some(image) = cover_art {
                let crease = |x: f32| {
                    let t = uv(x);
                    let fold = (1. - ((t - 0.052) * 54.).abs()).max(0.);
                    let glint = (1. - ((t - 0.067) * 63.).abs()).max(0.);
                    0.985 - 0.21 * (1. - t * 52.).max(0.) - 0.13 * fold + 0.055 * glint
                        - 0.08 * t.powi(32)
                };
                frame.book_panel(
                    a.outside,
                    b.outside,
                    uv(a.t),
                    uv(b.t),
                    0.5,
                    image,
                    crease,
                    0.018,
                );
            }
            if let Some(paper) = spread.filter(|_| open > 0.) {
                let page_u = |t: f32| if front { 0.5 + t * 0.5 } else { 0.5 - t * 0.5 };
                frame.book_panel(
                    a.inside,
                    b.inside,
                    page_u(a.t),
                    page_u(b.t),
                    0.495,
                    paper,
                    |u| {
                        let t = (u - 0.5).abs() * 2.;
                        0.98 - 0.48 * (-t * 18.).exp() - 0.082 * t.powi(5) + 0.036 * (t * PI).sin()
                    },
                    0.,
                );
            }
            for y in [-1., 1.] {
                let point = |section: Section, f: f32| {
                    let [x, z] = if f == 0. {
                        section.outside
                    } else {
                        section.inside
                    };
                    frame.book_point(
                        [x, z],
                        y * (0.5 - f * 0.005),
                        f,
                        section.t,
                        if y < 0. { 0.98 } else { 0.72 },
                        0.,
                    )
                };
                frame.face(
                    &[point(a, 0.), point(a, 1.), point(b, 1.), point(b, 0.)],
                    Surface::Leaves,
                );
            }
        }
        // The free edges of the page block are recessed under the jacket.
        let last = strips.last().unwrap();
        let outer = last.outside;
        let inner = last.inside;

        let (s, c) = if front {
            (open * PI * 0.94).sin_cos()
        } else {
            (0., 1.)
        };
        let inset = if front { -0.0025 } else { 0.0025 };
        let lip = [outer[0] + inset * s, outer[1] + inset * c];
        let paper = [
            outer[0] + 0.017 * w * c + inset * s,
            outer[1] - 0.017 * w * s + inset * c,
        ];
        for (p, q, h, k, material) in [
            (outer, lip, 0.5, 0.499, Surface::Solid([165., 153., 134.])),
            (lip, paper, 0.499, 0.495, Surface::Solid([102., 94., 83.])),
            (paper, inner, 0.495, 0.495, Surface::Leaves),
        ] {
            let corner = |pos, y, u, v| frame.book_point(pos, y, u, v, 0.94, 0.);
            frame.face(
                &[
                    corner(p, -h, 0., 0.),
                    corner(q, -k, 1., 0.),
                    corner(q, k, 1., 1.),
                    corner(p, h, 0., 1.),
                ],
                material,
            );
        }
    }
    frame.finish()
}

impl<'a> Frame<'a> {
    fn book_point(&self, [x, z]: Point, y: f32, u: f32, v: f32, light: f32, shine: f32) -> Vertex {
        let mut p = self.camera.point([x, y, z], [0., 0., 1.], 1.);
        p.u = u * p.inv_z;
        p.v = v * p.inv_z;
        p.light = light;
        p.shine = shine;
        p
    }

    fn book_panel(
        &mut self,
        a: Point,
        b: Point,
        u: f32,
        v: f32,
        half: f32,
        image: &'a Pixels,
        light: impl Fn(f32) -> f32,
        gloss: f32,
    ) {
        let corner = |pos, x, y| self.book_point(pos, (2. * y - 1.) * half, x, y, light(x), gloss);
        self.face(
            &[
                corner(a, u, 0.),
                corner(b, v, 0.),
                corner(b, v, 1.),
                corner(a, u, 1.),
            ],
            Surface::Jacket(image),
        );
    }
}
