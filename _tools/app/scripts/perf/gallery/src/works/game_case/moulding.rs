//! Console tray tooling. Dimensions are fractions of the closed case height.
//! Clamps, disc seats and catches have their own depth and move with the tray.
use super::{Frame, Pixels, Shell, Surface, Vertex};
use std::f32::consts::{FRAC_PI_2, TAU};

type Color = [f32; 3];
const SHADE: Color = [5., 7., 16.];
const EDGE: Color = [211., 230., 250.];

impl<'a> Frame<'a> {
    // Coordinates in the open spread increase to the right on either half.
    fn relief(
        &mut self,
        lid: bool,
        center: [f32; 2],
        size: [f32; 2],
        radius: f32,
        z: f32,
        h: f32,
        surface: Surface<'a>,
    ) {
        let sign = if lid { -1. } else { 1. };
        let radius = radius.min(size[0] * 0.49).min(size[1] * 0.49);
        let ring = |layer: f32, shrink: f32| {
            let mut pts = Vec::with_capacity(24);
            for (q, (sx, sy)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)]
                .into_iter()
                .enumerate()
            {
                for i in 0..=5 {
                    let (ny, nx) = ((q as f32 + i as f32 / 5.) * FRAC_PI_2).sin_cos();
                    let x = (size[0] * 0.5 - radius) * sx + nx * (radius - shrink);
                    let y = (size[1] * 0.5 - radius) * sy + ny * (radius - shrink);
                    let mut v = self.camera.point(
                        [sign * (center[0] + x), center[1] + y, sign * (z + layer)],
                        [sign * nx * 0.72, ny * 0.72, sign * 0.69],
                        1.,
                    );
                    v.u = (x / size[0] + 0.5) * v.inv_z;
                    v.v = (y / size[1] + 0.5) * v.inv_z;
                    pts.push(v);
                }
            }
            pts
        };
        let bevel = (h * 0.46).min(0.003).min(radius * 0.65);
        let mut top = ring(h, bevel);
        if h > 0. {
            let base = ring(0., 0.);
            let shoulder = ring(h - bevel, 0.);
            let color = match surface {
                Surface::Solid(c) | Surface::Glaze(c, _) => c,
                _ => self.tint,
            };
            for i in 0..top.len() {
                let j = (i + 1) % top.len();
                self.face(
                    &[base[i], base[j], shoulder[j], shoulder[i]],
                    Surface::Solid(color.map(|v| v * 0.55)),
                );
                self.face(
                    &[shoulder[i], shoulder[j], top[j], top[i]],
                    Surface::Solid(color.map(|v| v + 46.)),
                );
            }
        }
        for v in &mut top {
            v.light = 1.;
            v.shine = 0.;
        }
        self.face(&top, surface);
    }

    pub(super) fn wrap(&mut self, half: f32, d: f32, shell: Shell, spread: &'a Pixels, lid: bool) {
        let side = if lid { -1. } else { 1. };
        let z = -d + 0.0057;
        let tint = self.tint;
        let margin = (d + 0.012) / shell.spread_width(2. * half);
        let panel = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
            let mut p = self.camera.point(
                [side * x * (half - 0.012), 0.490 * y, side * z],
                [0., 0., side],
                1.,
            );
            p.u = (0.5 + side * margin + (x + side) * (0.5 - margin) * 0.5) * p.inv_z;
            p.v = (0.5 + y * 0.5) * p.inv_z;
            p
        });
        self.face(&panel, Surface::Liner(spread));
        let switch = matches!(shell, Shell::Switch);
        let rail = Surface::Glaze(tint, 0.62);
        for s in [-1., 1.] {
            self.relief(
                lid,
                [0., s * 0.478],
                [half * 1.91, 0.018],
                0.003,
                z,
                0.009,
                rail,
            );
            self.relief(
                lid,
                [s * (half - 0.019), 0.],
                [0.013, 0.96],
                0.004,
                z,
                0.009,
                rail,
            );
            if lid && !switch {
                self.relief(
                    lid,
                    [0., s * 0.444],
                    [half * 1.69, 0.020],
                    0.007,
                    z,
                    0.022,
                    rail,
                );
            }
            // Paired snap catches at the far edge, flanking the finger recess.
            let x = side * (half - 0.029);
            let y = s * 0.363;
            self.relief(lid, [x, y], [0.033, 0.10], 0.006, z, 0.019, rail);
            self.relief(
                lid,
                [x, y],
                [0.016, 0.069],
                0.003,
                z + 0.019,
                0.0005,
                Surface::Glaze(SHADE, 0.54),
            );
            self.relief(
                lid,
                [x - side * 0.009, y],
                [0.009, 0.071],
                0.002,
                z + 0.019,
                0.006,
                rail,
            );
        }
        self.relief(
            lid,
            [side * (half - 0.023), 0.],
            [0.023, 0.442],
            0.011,
            z,
            0.011,
            rail,
        );
        if switch && !lid {
            for y in [-0.32, 0.023] {
                self.spring(false, -half + 0.096, y, z + 0.0005, true);
            }
        } else if !switch && lid {
            for y in [-0.343, 0.343] {
                self.spring(true, -half + 0.091, y, z + 0.0005, false);
            }
        }
    }

    fn spring(&mut self, lid: bool, x: f32, y: f32, z: f32, solid: bool) {
        let tint = self.tint;
        let sign = if lid { -1. } else { 1. };
        self.relief(
            lid,
            [x + 0.008, y + 0.007],
            [0.127, 0.093],
            0.017,
            z,
            0.,
            Surface::Glaze(SHADE, 0.40),
        );
        self.relief(
            lid,
            [x + 0.006, y + 0.004],
            [0.122, 0.087],
            0.015,
            z + 0.0004,
            0.002,
            Surface::Glaze(tint, 0.22),
        );
        // Bend the free end of the sprung tab back toward the sheet.
        let mut last: Option<([Vertex; 4], f32)> = None;
        for (dx, h, width, light) in [
            (-0.057, 0.002, 0.037, 0.40),
            (-0.053, 0.018, 0.037, 1.5),
            (-0.045, 0.023, 0.037, 1.14),
            (-0.030, 0.022, 0.037, 0.93),
            (0.021, 0.013, 0.037, 0.84),
            (0.041, 0.012, 0.035, 1.04),
            (0.049, 0.015, 0.032, 1.45),
            (0.053, 0.018, 0.025, 0.67),
        ] {
            let row = [-width, -0.016, 0.016, width].map(|dy| {
                let mut p = self.camera.point(
                    [sign * (x + dx), y + dy, sign * (z + h)],
                    [0., -0.4, sign * 0.9],
                    light,
                );
                if dy == -width {
                    p.shine += 64.;
                }
                if solid {
                    let crest = (1. - ((dx + 0.045_f32) / 0.013).abs()).max(0.);
                    p.shine += crest * (43. + (0.5 - dy) * self.camera.yaw.1 * 22.);
                }
                p
            });
            if let Some((prev, start)) = last {
                for j in 0..3 {
                    if !solid && j == 1 && start >= -0.030 && dx <= 0.041 {
                        continue;
                    }
                    self.face(
                        &[prev[j], row[j], row[j + 1], prev[j + 1]],
                        Surface::Glaze(tint, 0.57),
                    );
                }
                self.face(
                    &[
                        prev[0],
                        row[0],
                        row[0].mix(row[1], 0.12),
                        prev[0].mix(prev[1], 0.12),
                    ],
                    Surface::Glaze(EDGE, 0.68),
                );
            }
            last = Some((row, dx));
        }
    }

    pub(super) fn cartridge(&mut self, half: f32, floor: f32, label: &'a Pixels) {
        let tint = self.tint;
        let z = floor + 0.001;
        let w = 0.127_f32.min(half * 0.60);
        let h = w * 1.46;
        let cy = 0.404 - h * 0.5;
        let body = [198., 41., 53.];
        let mut pad = |x, y, width, height, radius, base, rise, material| {
            self.relief(
                false,
                [x, cy + y],
                [width, height],
                radius,
                z + base,
                rise,
                material,
            )
        };
        pad(
            0.006,
            0.010,
            w + 0.049,
            h + 0.039,
            0.024,
            0.,
            0.,
            Surface::Glaze(SHADE, 0.59),
        );
        pad(
            0.,
            0.,
            w + 0.048,
            h + 0.030,
            0.021,
            0.0003,
            0.010,
            Surface::Glaze(tint, 0.75),
        );
        pad(
            0.,
            0.,
            w + 0.036,
            h + 0.019,
            0.015,
            0.0105,
            0.,
            Surface::Glaze(SHADE, 0.58),
        );
        pad(0., 0., w, h, 0.012, 0.011, 0.012, Surface::Solid(body));
        pad(
            0.,
            -h * 0.044,
            w * 0.906,
            h * 0.812,
            0.006,
            0.023,
            0.,
            Surface::Solid(body.map(|v| v * 0.55)),
        );
        pad(
            0.,
            -h * 0.044,
            w * 0.86,
            h * 0.773,
            0.005,
            0.0233,
            0.0004,
            Surface::Ink(label),
        );
        pad(
            0.,
            -h * 0.461,
            w * 0.26,
            0.004,
            0.001,
            0.0235,
            0.,
            Surface::Glaze(SHADE, 0.66),
        );
        for s in [-1., 1.] {
            for (side, dy) in [(-1., 0.232), (1., 0.353)] {
                let y = h * s * dy;
                pad(
                    side * (w * 0.5 + 0.011),
                    y,
                    0.018,
                    0.04,
                    0.003,
                    0.011,
                    0.009,
                    Surface::Solid(tint.map(|v| v * 0.43)),
                );
                pad(
                    side * (w * 0.5 + 0.002),
                    y,
                    0.023,
                    0.021,
                    0.004,
                    0.020,
                    0.005,
                    Surface::Glaze(tint, 0.80),
                );
            }
        }
    }

    pub(super) fn optical_disc(
        &mut self,
        half: f32,
        floor: f32,
        label: &'a Pixels,
        hit: Option<&mut Vec<[f32; 2]>>,
    ) {
        let r = (half * 0.89).min(0.36);
        let z = floor + 0.001;
        let center = [0., 0.];
        let tint = self.tint;
        // The four shallow scallops leave room to lift the disc by its rim.
        let mut prev: Option<[Vertex; 5]> = None;
        for j in 0..=160 {
            let a = TAU * j as f32 / 160.;
            let (y, x) = a.sin_cos();
            let cut = (((a - 0.84) * 4.).cos() - 0.48).max(0.) / 0.52;
            let out = 1.064 + 0.070 * cut;
            let row = [
                (0.99, 0.002, 0.32),
                (1.016, 0.018 * (1. - 0.6 * cut), 1.05),
                (out - 0.023, 0.021 * (1. - 0.65 * cut), 1.24),
                (out, 0.017 * (1. - 0.65 * cut), 0.86),
                (out + 0.012, 0.001, 0.42),
            ]
            .map(|(f, h, l)| {
                self.camera
                    .point([x * r * f, y * r * f, z + h], [x * 0.73, y * 0.73, 0.68], l)
            });
            if let Some(p) = prev {
                for k in 0..4 {
                    let mat = if k == 2 {
                        Surface::Glaze(EDGE, 0.25)
                    } else {
                        Surface::Glaze(tint, 0.69)
                    };
                    self.face(&[p[k], row[k], row[k + 1], p[k + 1]], mat);
                }
            }
            prev = Some(row);
        }
        self.face(
            &self.circle([0.004, 0.007], r * 1.007, z + 0.005),
            Surface::Glaze(SHADE, 0.70),
        );
        let bottom = self.circle(center, r, z + 0.010);
        let top = self.circle(center, r, z + 0.017);
        if let Some(hit) = hit {
            hit.extend(
                top.iter()
                    .map(|v| [v.x / self.width as f32, v.y / self.height as f32]),
            );
        }
        self.connect(&bottom, &top);
        self.face(&top, Surface::Solid([179., 195., 212.]));
        self.round(center, r * 0.994, z + 0.0174, [52., 55., 64.]);
        let mut print = self.circle(center, r * 0.981, z + 0.018);
        for p in &mut print {
            let u = p.u / p.inv_z;
            let v = p.v / p.inv_z;
            let gleam = (u - 0.35 * v - 0.30 + 0.62 * self.camera.yaw.0).abs();
            p.shine = 4. + 29. * (1. - gleam * 4.2).max(0.);
        }
        self.face(&print, Surface::Ink(label));
        // Iridescent edge visible outside the printed area.
        let inner = self.circle(center, r * 0.982, z + 0.0182);
        let outer = self.circle(center, r * 0.992, z + 0.0182);
        for i in 0..inner.len() {
            let j = (i + 1) % inner.len();
            let a = TAU * i as f32 / inner.len() as f32 + self.camera.yaw.0;
            let color =
                [0., 2.1, 4.2].map(|t| 171. + 46. * (6. * a + t).cos() + 32. * (2. * a).sin());
            self.face(
                &[inner[i], inner[j], outer[j], outer[i]],
                Surface::Solid(color),
            );
        }
        for (size, h, col) in [
            (0.176, 0.0185, [49., 51., 63.]),
            (0.168, 0.019, [187., 201., 215.]),
            (0.154, 0.0194, [90., 108., 146.]),
            (0.148, 0.0197, [151., 174., 204.]),
            (0.134, 0.020, [18., 35., 70.]),
            (0.122, 0.0205, tint),
        ] {
            self.round(center, r * size, z + h, col);
        }
        // A spring-loaded centre with a triangular release and three split jaws.
        for j in 0..3 {
            let angle = -FRAC_PI_2 + TAU * j as f32 / 3.;
            let point = |camera: &super::Camera, offset: f32, rad: f32, rise: f32, light: f32| {
                let (y, x) = (angle + offset).sin_cos();
                camera.point(
                    [x * r * rad, y * r * rad, z + rise],
                    [x * 0.58, y * 0.58, 0.81],
                    light,
                )
            };
            let tip = point(&self.camera, 0., 0.113, 0.030, 1.12);
            let next = point(&self.camera, TAU / 3., 0.113, 0.030, 1.12);
            let base = point(&self.camera, 0., 0., 0.031, 0.88);
            self.face(&[base, tip, next], Surface::Solid(tint));
            let mut last = [
                point(&self.camera, 0.13, 0.117, 0.023, 0.40),
                point(&self.camera, 0.13, 0.135, 0.025, 1.04),
            ];
            for i in 1..=12 {
                let a = 0.13 + (TAU / 3. - 0.26) * i as f32 / 12.;
                let jaw = [
                    point(&self.camera, a, 0.117, 0.023, 0.40),
                    point(&self.camera, a, 0.135, 0.025, 1.04),
                ];
                self.face(&[last[0], last[1], jaw[1], jaw[0]], Surface::Plastic);
                last = jaw;
            }
            self.face(
                &[
                    tip,
                    next,
                    point(&self.camera, TAU / 3., 0.121, 0.024, 0.7),
                    point(&self.camera, 0., 0.121, 0.024, 0.7),
                ],
                Surface::Solid(EDGE),
            );
        }
    }
}
