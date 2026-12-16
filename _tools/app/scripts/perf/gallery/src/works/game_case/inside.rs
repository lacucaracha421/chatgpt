//! Interior mouldings. Coordinates follow the tray, including during a fold.
use super::{print::Interior, Frame, Inserts, Pixels, Shell, Surface, Vertex};
use std::f32::consts::TAU;

fn tone(rgb: [f32; 3], k: f32) -> [f32; 3] {
    rgb.map(|v| v * k)
}
const BLACK: [f32; 3] = [24., 25., 29.];
const SILVER: [f32; 3] = [192., 199., 206.];

// Crop the printed artwork to the label without stretching the illustration.
fn fit(points: &mut [Vertex], source: &Pixels, ratio: f32) {
    let scale = ratio * source.height() as f32 / source.width() as f32;
    let u = scale.min(1.);
    let v = (1. / scale).min(1.);
    for p in points {
        p.u = p.u * u + 0.5 * (1. - u) * p.inv_z;
        p.v = p.v * v + 0.25 * (1. - v) * p.inv_z;
    }
}

impl<'a> Frame<'a> {
    // Raised pieces and recessed borders share a bevel profile. For the lid
    // we work in the reader's coordinates, with the label facing inward.
    fn plate(
        &mut self,
        xy: [f32; 2],
        size: [f32; 2],
        z: f32,
        rise: f32,
        color: [f32; 3],
        print: Option<&'a Pixels>,
        lid: bool,
    ) {
        let sign = if lid { -1. } else { 1. };
        let corner = |x: f32, y: f32, height: f32, inset: f32, light: f32| {
            let mut v = self.camera.point(
                [
                    sign * (xy[0] + x * (size[0] * 0.5 - inset)),
                    xy[1] + y * (size[1] * 0.5 - inset),
                    sign * height,
                ],
                [0., 0., sign],
                1.,
            );
            v.u = (0.5 + x * 0.5) * v.inv_z;
            v.v = (0.5 + y * 0.5) * v.inv_z;
            v.light = light;
            v.shine = 0.;
            v
        };
        let ring = |height: f32, inset: f32, light: f32| {
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(x, y)| corner(x, y, height, inset, light))
        };
        let bevel = 0.003_f32
            .min(size[0] * 0.14)
            .min(size[1] * 0.14)
            .min(rise * 0.5);
        let base = ring(z, 0., 0.38);
        let mut face = ring(z + rise, bevel, 1.);
        if let Some(image) = print.filter(|_| !lid) {
            fit(&mut face, image, size[0] / size[1]);
        }
        for i in 0..4 {
            let j = (i + 1) % 4;
            let edge = if i == 0 || i == 3 {
                color.map(|v| v + 55.)
            } else {
                tone(color, 0.44)
            };
            self.face(&[base[i], base[j], face[j], face[i]], Surface::Solid(edge));
        }
        self.face(
            &face,
            print.map(Surface::Ink).unwrap_or(Surface::Solid(color)),
        );
    }

    pub(super) fn inner_hinge(&mut self, half: f32, depth: f32) {
        for (a, b, light) in [
            (-1., -0.60, 0.72),
            (-0.60, -0.54, 0.24),
            (-0.54, -0.50, 1.4),
            (-0.50, 0.50, 0.66),
            (0.50, 0.54, 1.4),
            (0.54, 0.60, 0.24),
            (0.60, 1., 0.72),
        ] {
            let p = |y, z| {
                self.camera
                    .point([-half + 0.003, y, z * depth], [1., 0., 0.], light)
            };
            self.face(
                &[p(-0.5, a), p(-0.5, b), p(0.5, b), p(0.5, a)],
                Surface::Plastic,
            );
        }
    }

    pub(super) fn manual(&mut self, half: f32, d: f32, shell: Shell, art: &'a Inserts) {
        let manual = match &art.inside {
            Interior::Wrap { spread, .. } => return self.wrap(half, d, shell, spread, true),
            Interior::Booklet { manual, .. } => manual,
        };
        let floor = -d + 0.005;
        let width = 1.59 * half;
        let x = 0.018 * half;
        for (offset, h, color) in [
            (0.013, 0.003, [15., 15., 17.]),
            (0.008, 0.005, [163., 157., 145.]),
            (0.004, 0.007, [222., 216., 202.]),
            (0., 0.010, [246., 241., 231.]),
        ] {
            self.plate(
                [x + offset, offset],
                [width, 0.80],
                floor,
                h,
                color,
                (offset == 0.).then_some(manual),
                true,
            );
        }
        for y in [-0.24, 0.24] {
            self.plate(
                [x - width * 0.5 + 0.014, y],
                [0.004, 0.043],
                floor + 0.010,
                0.0015,
                SILVER,
                None,
                true,
            );
        }
        for y in [-0.30, 0.16] {
            self.plate(
                [-half * 0.846, y],
                [half * 0.194, 0.067],
                floor,
                0.018,
                [51., 54., 61.],
                None,
                true,
            );
            self.plate(
                [-half * 0.78, y],
                [half * 0.038, 0.065],
                floor + 0.018,
                0.003,
                [88., 89., 96.],
                None,
                true,
            );
        }
    }

    pub(super) fn media(
        &mut self,
        half: f32,
        d: f32,
        shell: Shell,
        cover: &'a Pixels,
        art: &'a Inserts,
    ) {
        let floor = -d + 0.005;
        match &art.inside {
            Interior::Wrap { spread, label } => {
                self.wrap(half, d, shell, spread, false);
                if matches!(shell, Shell::Switch | Shell::Switch2) {
                    self.cartridge(half, floor, shell, label);
                } else {
                    self.optical_disc(half, floor, label);
                }
            }
            Interior::Booklet { lining, .. } => {
                let base = tone(self.tint, 0.52).map(|v| v + 8.);
                self.plate(
                    [0., 0.],
                    [half * 1.90, 0.964],
                    floor,
                    0.001,
                    base,
                    Some(lining),
                    false,
                );
                self.disc(half, floor, base, cover);
            }
        }
    }

    pub(super) fn circle(&self, center: [f32; 2], radius: f32, z: f32) -> Vec<Vertex> {
        (0..96)
            .map(|i| {
                let (y, x) = (TAU * i as f32 / 96.).sin_cos();
                let mut p = self.camera.point(
                    [center[0] + radius * x, center[1] + radius * y, z],
                    [0., 0., 1.],
                    1.,
                );
                p.u = (0.5 + 0.5 * x) * p.inv_z;
                p.v = (0.5 + 0.5 * y) * p.inv_z;
                p.light = 0.98 - 0.065 * y;
                p.shine = 0.;
                p
            })
            .collect()
    }

    pub(super) fn round(
        &mut self,
        center: [f32; 2],
        radius: f32,
        z: f32,
        color: [f32; 3],
        print: Option<&'a Pixels>,
    ) {
        let mut face = self.circle(center, radius, z);
        if let Some(image) = print {
            fit(&mut face, image, 1.);
        }
        self.face(
            &face,
            print.map(Surface::Ink).unwrap_or(Surface::Solid(color)),
        );
    }

    fn disc(&mut self, half: f32, z: f32, base: [f32; 3], cover: &'a Pixels) {
        let center = [0., -0.04];
        let r = (0.86 * half).min(0.421);
        let lower = self.circle(center, r, z + 0.002);
        let upper = self.circle(center, r, z + 0.013);
        self.connect(&lower, &upper);
        self.face(&upper, Surface::Solid(base));
        self.round(center, r * 0.984, z + 0.0131, [12., 12., 17.], None);
        for side in [-1., 1.] {
            self.round(
                [r * side, -0.04],
                0.104 * r,
                z + 0.0133,
                tone(base, 0.31),
                None,
            );
        }
        self.round(center, r * 0.952, z + 0.014, SILVER, None);
        self.round(
            center,
            r * 0.936,
            z + 0.0145,
            [142., 148., 156.],
            Some(cover),
        );
        for (radius, height, color) in [
            (0.255, 0.015, BLACK),
            (0.243, 0.0155, SILVER),
            (0.217, 0.016, [83., 88., 92.]),
            (0.202, 0.017, [224., 226., 221.]),
            (0.163, 0.018, BLACK),
        ] {
            self.round(center, r * radius, z + height, color, None);
        }
        for petal in 0..15 {
            let mut points = Vec::with_capacity(4);
            for (t, rad, h) in [
                (0., 0.077, 0.024),
                (0., 0.148, 0.021),
                (0.78, 0.148, 0.021),
                (0.78, 0.077, 0.024),
            ] {
                let (s, c) = ((petal as f32 + t) * TAU / 15.).sin_cos();
                points.push(self.camera.point(
                    [r * rad * c, -0.04 + r * rad * s, z + h],
                    [0.45 * c, 0.45 * s, 0.89],
                    1.,
                ));
            }
            self.face(&points, Surface::Plastic);
        }
        self.round(center, 0.081 * r, z + 0.024, base.map(|c| c + 36.), None);
        self.round(center, 0.07 * r, z + 0.025, base, None);
    }
}
