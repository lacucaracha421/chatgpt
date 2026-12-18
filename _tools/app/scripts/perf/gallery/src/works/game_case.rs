//! A hinged game package in units of case height. The shelf and the turn
//! worker share the mesh and materials. No graphics context per tile.
use super::Pixels;
use rayon::prelude::*;
mod inside;
mod orbit;
pub(super) use orbit::Rotation;
mod paperback;
pub(super) use paperback::draw as book;
pub(super) use print::{book_back, book_spine, title_spread};
mod moulding;
mod print;
pub(super) use print::{print_spine, Inserts};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Default)]
pub(super) enum Shell {
    Switch,
    #[default]
    PlayStation,
}

impl Shell {
    pub(super) fn for_device(name: &str) -> Self {
        // An explicit device wins over the first release platform.
        let name = name
            .split('·')
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let compact = name.replace([' ', '-'], "");
        let word = |options: &[&str]| {
            name.split(|c: char| !c.is_alphanumeric())
                .any(|part| options.contains(&part))
        };
        let has = |options: &[&str]| options.iter().any(|part| compact.contains(part));
        if has(&[
            "nintendo",
            "닌텐도",
            "switch",
            "스위치",
            "gameboy",
            "gamecube",
            "wii",
            "famicom",
            "familycomputer",
            "virtualboy",
        ]) || word(&["n64", "nes", "snes", "ds", "dsi", "3ds", "3dsi"])
        {
            Self::Switch
        } else {
            Self::PlayStation
        }
    }

    fn depth(self) -> f32 {
        match self {
            Self::Switch => 11. / 170.,
            Self::PlayStation => 13. / 172.,
        }
    }

    fn spread_width(self, ratio: f32) -> f32 {
        2. * ratio + self.depth() - 0.024
    }

    fn color(self) -> [f32; 3] {
        match self {
            Self::Switch => [212., 34., 48.],
            Self::PlayStation => [35., 85., 176.],
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    x: f32,
    y: f32,
    inv_z: f32,
    u: f32,
    v: f32,
    light: f32,
    shine: f32,
}

impl Vertex {
    fn mix(self, b: Self, t: f32) -> Self {
        let mix = |a, b| a + (b - a) * t;
        Self {
            x: mix(self.x, b.x),
            y: mix(self.y, b.y),
            inv_z: mix(self.inv_z, b.inv_z),
            u: mix(self.u, b.u),
            v: mix(self.v, b.v),
            light: mix(self.light, b.light),
            shine: mix(self.shine, b.shine),
        }
    }
}

// The spine and the lid each travel a quarter turn. The second pivot
// follows the far end of the spine, keeping both joins closed throughout.
#[derive(Clone, Copy)]
struct Joint {
    yaw: (f32, f32),
    x: f32,
    z: f32,
}
impl Joint {
    fn new(turn: f32, half: f32, depth: f32, pivot: f32) -> Self {
        let (s, c) = turn.sin_cos();
        let (a, b) = pivot.sin_cos();
        Self {
            yaw: (a, b),
            x: -half - depth * s + b * half - a * depth * 0.5,
            z: depth * (c - 0.5) - a * half - b * depth * 0.5,
        }
    }
    fn rotate(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw;
        [c * x + s * z, y, c * z - s * x]
    }
    fn point(self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = self.rotate(p);
        [x + self.x, y, z + self.z]
    }
}

struct Camera {
    center: [f32; 2],
    joint: Joint,
    yaw: (f32, f32),
    axes: [[f32; 3]; 3],
    distance: f32,
    scale: f32,
    offset: [f32; 2],
}

impl Camera {
    fn new(rotation: Rotation, joint: Joint, center: [f32; 2], distance: f32) -> Self {
        let axes = rotation.axes();
        Self {
            center,
            joint,
            // The depth coefficients also tell which side of each panel faces us.
            yaw: (-axes[2][0], axes[2][2]),
            axes,
            distance,
            scale: 1.,
            offset: [0.; 2],
        }
    }
    fn rotate(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        self.axes.map(|[a, b, c]| a * x + b * y + c * z)
    }

    fn point(&self, pos: [f32; 3], normal: [f32; 3], ambient: f32) -> Vertex {
        let [x, y, z] = self.joint.point(pos);
        let [x, y, z] = self.rotate([x - self.center[0], y, z - self.center[1]]);
        let [nx, ny, nz] = self.rotate(self.joint.rotate(normal));
        let inv_z = 1. / (self.distance - z);
        let diffuse = (-0.48 * nx - 0.69 * ny + 0.54 * nz).max(0.);
        // Two tall softboxes pick up the curved lips and the hinge.
        let strip = (-0.80 * nx + 0.60 * nz).max(0.).powi(28)
            + 0.68 * (0.84 * nx + 0.54 * nz).max(0.).powi(42);
        let top = (0.55 * nz - 0.83 * ny).max(0.).powi(16);
        Vertex {
            x: self.offset[0] + x * self.scale * inv_z,
            y: self.offset[1] + y * self.scale * inv_z,
            inv_z,
            light: (0.5 + 0.68 * diffuse) * ambient,
            shine: (strip * 89. + top * 111. + 9. * diffuse) * ambient * (0.94 - 0.32 * pos[1]),
            ..Default::default()
        }
    }
}

struct Face<'a> {
    vertices: std::ops::Range<usize>,
    rows: std::ops::Range<usize>,
    surface: Surface<'a>,
}

struct Frame<'a> {
    camera: Camera,
    width: usize,
    height: u32,
    vertices: Vec<Vertex>,
    faces: Vec<Face<'a>>,
    tint: [f32; 3],
}

#[derive(Clone, Copy)]
enum Surface<'a> {
    Plastic,
    Leaves,
    Jacket(&'a Pixels),
    Ink(&'a Pixels),
    Glaze([f32; 3], f32),
    Liner(&'a Pixels),
    Solid([f32; 3]),
    Print {
        image: &'a Pixels,
        spine: bool,
        light: f32,
    },
}

impl<'a> Frame<'a> {
    fn new(shell: Shell, half: f32, rotation: Rotation, height: u32, opening: f32) -> Self {
        let d = shell.depth() * 0.5;
        let turn = FRAC_PI_2 * opening;
        let base = Joint::new(0., half, 2. * d, 0.);
        let lid = Joint::new(turn, half, 2. * d, -2. * turn);
        let mut camera = Camera::new(
            rotation,
            base,
            [-(half + d) * opening * opening * (3. - 2. * opening), 0.],
            (9. + 9. * opening) * (2. * half).max(1.),
        );
        let (mut left, mut right, mut top, mut bottom) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for (joint, sign) in [(base, -1.), (lid, 1.)] {
            camera.joint = joint;
            for x in [-half, half] {
                for y in [-0.5, 0.5] {
                    for z in [0., sign * d] {
                        let p = camera.point([x, y, z], [0., 0., 1.], 1.);
                        left = left.min(p.x);
                        right = right.max(p.x);
                        top = top.min(p.y);
                        bottom = bottom.max(p.y);
                    }
                }
            }
        }
        camera.joint = base;
        Self::framed(
            camera,
            height,
            [right.max(-left), bottom.max(-top)],
            shell.color(),
        )
    }
    fn framed(mut camera: Camera, height: u32, radius: [f32; 2], tint: [f32; 3]) -> Self {
        // Fix magnification and the pivot. Cropping to the rotated bounds and
        // refitting each frame made thin edges swell and the case lurch.
        camera.scale = (height as f32 - 2.) * camera.distance * 0.94;
        let extent = |radius: f32| (2. * radius * camera.scale).ceil() as usize + 4;
        let width = extent(radius[0]);
        let height = height.max(extent(radius[1]) as u32);
        camera.offset = [width as f32 * 0.5, height as f32 * 0.5];
        Self {
            camera,
            width,
            height,
            vertices: Vec::with_capacity(4096),
            faces: Vec::with_capacity(1024),
            tint,
        }
    }

    fn face(&mut self, vertices: &[Vertex], surface: Surface<'a>) {
        let mut lo = vertices[0].y;
        let mut hi = lo;
        for p in vertices {
            lo = lo.min(p.y);
            hi = hi.max(p.y);
        }
        let rows =
            (lo - 0.5).ceil() as usize..((hi - 0.5).ceil() as usize).min(self.height as usize);
        if rows.is_empty() {
            return;
        }
        let start = self.vertices.len();
        self.vertices.extend_from_slice(vertices);
        self.faces.push(Face {
            vertices: start..self.vertices.len(),
            rows,
            surface,
        });
    }

    // Each band owns its depth buffer. Reuse the projected mesh and preserve
    // drawing order without copying textures or reducing resolution on drag.
    fn finish(self) -> Pixels {
        let mut pixels = Pixels::new(self.width as u32, self.height);
        let dst = pixels.make_mut_bytes();
        if self.height < 512 {
            self.band(0, dst);
        } else {
            const ROWS: usize = 32;
            dst.par_chunks_mut(4 * self.width * ROWS)
                .enumerate()
                .for_each(|(i, band)| self.band(i * ROWS, band));
        }
        pixels
    }

    fn band(&self, first: usize, dst: &mut [u8]) {
        let end = first + dst.len() / (4 * self.width);
        let mut depth = vec![0.; dst.len() / 4];
        // Interpolate texture coordinates divided by depth to keep the print registered.
        for face in &self.faces {
            let vertices = &self.vertices[face.vertices.clone()];
            for y in face.rows.start.max(first)..face.rows.end.min(end) {
                let py = y as f32 + 0.5;
                let mut last = vertices[vertices.len() - 1];
                let mut start = None;
                for &p in vertices {
                    if (last.y <= py) != (p.y <= py) {
                        let cross = last.mix(p, (py - last.y) / (p.y - last.y));
                        if let Some(a) = start {
                            self.span(dst, &mut depth, y - first, a, cross, face.surface);
                            break;
                        }
                        start = Some(cross);
                    }
                    last = p;
                }
            }
        }
    }
    fn span(
        &self,
        dst: &mut [u8],
        depth: &mut [f32],
        y: usize,
        mut a: Vertex,
        mut b: Vertex,
        surface: Surface,
    ) {
        if a.x > b.x {
            std::mem::swap(&mut a, &mut b);
        }
        let left = (a.x - 0.5).ceil() as usize;
        let right = ((b.x - 0.5).ceil() as usize).min(self.width);
        let step = 1. / (b.x - a.x);

        for x in left..right {
            let i = y * self.width + x;
            let p = a.mix(b, (x as f32 + 0.5 - a.x) * step);
            if p.inv_z < depth[i] {
                continue;
            }
            depth[i] = p.inv_z;
            let rgb = match surface {
                Surface::Jacket(image) => {
                    let (u, v) = (p.u / p.inv_z, p.v / p.inv_z);
                    let ink = sample(image, u, v, self.tint);
                    let line = (u + v * 0.28 + self.camera.yaw.0 * 0.71 - 0.74).abs();
                    let gleam =
                        p.shine * ((1. - 3.8 * line).max(0.) + 0.8 * (1. - 17. * line).max(0.));
                    ink.map(|c| (p.light * c + (255. - c) * gleam) as u8)
                }
                Surface::Leaves => {
                    let (u, v) = (p.u / p.inv_z, p.v / p.inv_z);
                    let leaf = (u * 87. + 0.09 * (v * 13.).sin()).fract();
                    let grain = 6. * (u * 841.).sin() + 3. * (u * 104.).cos()
                        - 14. * (1. - leaf * 3.).max(0.);
                    let seam = 0.16 * (1. - u * 8.).max(0.);
                    [244., 238., 220.].map(|c| ((c + grain) * (p.light - seam)) as u8)
                }
                Surface::Plastic => self.tint.map(|value| (value * p.light + p.shine) as u8),
                Surface::Solid(color) => color.map(|v| (v * p.light + p.shine) as u8),
                Surface::Ink(tex) => sample(tex, p.u / p.inv_z, p.v / p.inv_z, self.tint)
                    .map(|v| (v * p.light + p.shine) as u8),
                Surface::Glaze(color, opacity) => std::array::from_fn(|c| {
                    let under = dst[i * 4 + c] as f32;
                    (under + (color[c] * p.light - under) * opacity + p.shine) as u8
                }),
                Surface::Liner(tex) => {
                    let (u, v) = (p.u / p.inv_z, p.v / p.inv_z);
                    let band = (u + 0.37 * v + 0.65 * self.camera.yaw.0 - 0.74).abs();
                    let sheen = 0.018
                        + 0.06 * (1. - band * 4.).max(0.).powi(2)
                        + 0.04 * (1. - band * 45.).max(0.);
                    sample(tex, u, v, self.tint).map(|c| (c + (255. - c) * sheen) as u8)
                }
                Surface::Print {
                    image,
                    spine,
                    light,
                } => {
                    let z = 1. / p.inv_z;
                    let (u, v) = (p.u * z, p.v * z);
                    let color = sample(image, u, v, self.tint);
                    let s = self.camera.yaw.0;
                    let shine = if spine {
                        0.13 * (1. - (u - 0.27).abs() * 3.8).max(0.) + 0.025
                    } else {
                        let band = (u + 0.51 * v + s * 0.67 - 1.18).abs();
                        0.075 * (1. - band * 2.7).max(0.).powi(2)
                            + 0.015 * (1. - v)
                            + 0.028 * (1. - (band - 0.13).abs() * 10.).max(0.).powi(2)
                    };
                    color.map(|val| (val * light + (255. - val) * shine) as u8)
                }
            };
            dst[i * 4..i * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }

    fn connect(&mut self, a: &[Vertex], b: &[Vertex]) {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            self.face(&[a[i], a[j], b[j], b[i]], Surface::Plastic);
        }
    }

    // Sweep each tray from the recessed joint out to its rounded outer lip.
    // The opening edge has a finger recess in both halves.
    fn tray(&mut self, half: f32, depth: f32, sign: f32, hollow: bool) {
        let mut prev = Vec::new();
        let mut lip = Vec::new();
        let mut rim_positions = Vec::new();
        for (fraction, inset, tilt, ao) in [
            (0., 0.006, 0., 0.24),
            (0.07, 0.006, 0., 0.26),
            (0.10, 0.0015, -0.78, 0.65),
            (0.16, 0., -0.24, 0.98),
            (0.24, 0.0004, 0., 1.05),
            (0.72, 0.0004, 0., 0.92),
            (0.81, 0., 0.10, 1.15),
            (0.90, 0.0006, 0.46, 1.12),
            (0.97, 0.0023, 0.88, 1.),
            (1., 0.005, FRAC_PI_2, 1.),
        ] {
            let (nz, radial) = tilt.sin_cos();
            let mut ring = Vec::with_capacity(48);
            let mut add = |x, y, nx, ny, grip| {
                let recess = grip * (1. - fraction) * (1. - fraction);
                if fraction == 0. {
                    rim_positions.push([x, y]);
                }
                ring.push(self.camera.point(
                    [
                        x - recess * 0.012,
                        y,
                        sign * depth * fraction * (1. + 0.9 * recess),
                    ],
                    [nx * radial, ny * radial, nz * sign],
                    ao * (1. - 0.85 * recess),
                ));
            };
            for (corner, (sx, sy)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .into_iter()
                .enumerate()
            {
                let radius = if sx < 0. { 0.010 } else { 0.019 };
                for j in 0..=7 {
                    let (ny, nx) = ((2. + corner as f32 + j as f32 / 7.) * FRAC_PI_2).sin_cos();
                    add(
                        (half - radius) * sx + (radius - inset) * nx,
                        (0.5 - radius) * sy + (radius - inset) * ny,
                        nx,
                        ny,
                        0.,
                    );
                }
                if corner == 1 {
                    for j in -6..=6 {
                        let t = j as f32 / 6.;
                        add(
                            half - inset,
                            t * 0.081,
                            1.,
                            0.,
                            (t * FRAC_PI_2).cos().powi(2),
                        );
                    }
                }
            }
            if fraction == 0. {
                lip = ring.clone();
            }
            if !prev.is_empty() {
                self.connect(&prev, &ring);
            }
            prev = ring;
        }
        self.face(&prev, Surface::Plastic);
        if hollow {
            let mut last = lip;
            for (z, shade) in [(0., 1.15), (sign * (depth - 0.005), 0.48)] {
                let inner: Vec<_> = rim_positions
                    .iter()
                    .map(|&[x, y]| {
                        self.camera.point(
                            [x * (half - 0.012) / (half - 0.006), y * 0.984, z],
                            [0., 0., -sign],
                            shade,
                        )
                    })
                    .collect();
                self.connect(&last, &inner);
                last = inner;
            }
            self.face(&last, Surface::Plastic);
        }
    }

    // Return the exact projected fold to the spine. Only the two corners at
    // the opening have an inset and radius.
    fn sleeve(
        &mut self,
        half: f32,
        depth: f32,
        image: Option<&'a Pixels>,
        side: f32,
    ) -> [Vertex; 2] {
        let outer = half - 0.0085;
        let height = 0.490;
        let radius = 0.010;
        let point = |x: f32, y: f32| {
            let mut p = self
                .camera
                .point([x, y, side * (depth + 0.0003)], [0., 0., side], 1.);
            let u = (x + half) / (outer + half);
            p.u = if side > 0. { u } else { 1. - u } * p.inv_z;
            p.v = (0.5 + y / (2. * height)) * p.inv_z;
            p
        };
        let fold = [point(-half, -height), point(-half, height)];
        let (s, c) = self.camera.yaw;
        let (js, jc) = self.camera.joint.yaw;
        let facing = side * (c * jc - s * js);
        if let Some(image) = image.filter(|_| facing > -0.2) {
            let mut print = Vec::with_capacity(14);
            print.push(fold[0]);
            for (sy, start) in [(-1., -1.), (1., 0.)] {
                for j in 0..=5 {
                    let (ny, nx) = ((j as f32 / 5. + start) * FRAC_PI_2).sin_cos();
                    print.push(point(
                        outer - radius + radius * nx,
                        (height - radius) * sy + radius * ny,
                    ));
                }
            }
            print.push(fold[1]);
            self.face(
                &print,
                Surface::Print {
                    image,
                    spine: false,
                    light: 0.94 + 0.06 * facing,
                },
            );
        }
        fold
    }

    fn hinge(
        &mut self,
        half: f32,
        depth: f32,
        turn: f32,
        spine: &'a Pixels,
        cover: &'a Pixels,
        back: Option<&'a Pixels>,
    ) {
        // Each end column shares its screen positions and depth with the
        // adjacent panel, while retaining its own print coordinates.
        let mut folds = [[Vertex::default(); 2]; 2];
        let column = |camera: &Camera, u: f32| {
            let t = 2. * u - 1.;
            let light = (1. - 0.61 * (1. - (t.abs() - 0.84).abs() * 12.).max(0.))
                * (1. - 0.16 * (1. - t.abs()));
            [-1., -0.980, 0.980, 1.].map(|v: f32| {
                camera.point(
                    [-half - 0.002 * (1. - t * t), 0.5 * v, depth * t],
                    [-1., 0., t * 0.24],
                    light,
                )
            })
        };
        // The tray bevel withdraws from the hinge pin. Wrap a solid flexible
        // strip around each pin, with both ends buried inside the moulding.
        let spine_joint = self.camera.joint;
        for (side, joint) in [
            (-1., Joint::new(0., half, 2. * depth, 0.)),
            (1., Joint::new(turn, half, 2. * depth, -2. * turn)),
        ] {
            self.camera.joint = spine_joint;
            let edge = column(&self.camera, (side + 1.) * 0.5);
            let inner = [-0.5, 0.5].map(|y| {
                self.camera
                    .point([-half + 0.003, y, side * depth], [1., 0., 0.], 0.72)
            });
            let rise = 0.003 + (depth * 0.84 - 0.003) * turn.sin();
            let cap_base = [-0.486, 0.486]
                .map(|y| self.camera.point([-half + rise, y, 0.], [1., 0., 0.], 0.75));
            let cap = [-0.5, 0.5].map(|y| {
                [0.003, rise].map(|inset| {
                    self.camera
                        .point([-half + inset, y, 0.], [0., 2. * y, 0.], 0.75)
                })
            });
            self.camera.joint = joint;
            let front = side > 0.;
            folds[usize::from(front)] =
                self.sleeve(half, depth, if front { Some(cover) } else { back }, side);
            let strip = |inset: f32, rise: f32, light: f32| {
                [-0.499, 0.499].map(|y| {
                    self.camera.point(
                        [-half + inset, y, side * (depth - rise)],
                        [-0.5, 0., side * 0.86],
                        light,
                    )
                })
            };
            let outer = strip(0.011, 0.001, 0.86);
            let fold = strip(0.003, 0.0006, 0.46);
            let inside = strip(0.009, 0.007, 0.62);
            let path = [outer, fold, [edge[0], edge[3]], inner, inside];
            for pair in path.windows(2) {
                let [a, b] = pair[0];
                let [c, d] = pair[1];
                self.face(&[a, b, d, c], Surface::Plastic);
            }
            for i in 0..2 {
                // Continue the top and bottom rail over the rounded tray corner.
                let y = i as f32 - 0.5;
                let rail = [0.81, 0.16].map(|t| {
                    self.camera
                        .point([-half + 0.012, y, side * depth * t], [0., 2. * y, 0.], 0.75)
                });
                // The end cap has a short return into the tray. Without that
                // wall, the background shows through when looking along the rail.
                let rail_base = self.camera.point(
                    [-half + 0.012, y * 0.972, side * depth * 0.16],
                    [0., 0., -side],
                    0.70,
                );
                let pin_base = self.camera.point(
                    [-half + 0.009, y * 0.972, side * (depth - 0.007)],
                    [1., 0., 0.],
                    0.62,
                );
                self.face(&[inside[i], rail[1], rail_base, pin_base], Surface::Plastic);
                self.face(
                    &[rail[1], cap[i][1], cap_base[i], rail_base],
                    Surface::Plastic,
                );
                let rim = [edge[3 * i], rail[0], rail[1], cap[i][1]];
                self.face(&rim, Surface::Plastic);
                self.face(
                    &[cap[i][0], cap[i][1], rail[1], inside[i], inner[i]],
                    Surface::Plastic,
                );
                self.face(&[rail[1], rail[0], outer[i], inside[i]], Surface::Plastic);
                for pair in path[1..].windows(2) {
                    self.face(&[outer[i], pair[0][i], pair[1][i]], Surface::Plastic);
                }
            }
        }
        self.camera.joint = spine_joint;
        let (s, c) = self.camera.yaw;
        let (js, jc) = spine_joint.yaw;
        let paper = Surface::Print {
            image: spine,
            spine: true,
            light: 0.71 + 0.23 * (s * jc + c * js),
        };
        let section = |camera: &Camera, step: usize| {
            let u = step as f32 / 24.;
            let mut line = column(camera, u);
            if step == 0 || step == 24 {
                line[1..3].copy_from_slice(&folds[step / 24]);
            }
            for (i, p) in line[1..3].iter_mut().enumerate() {
                p.u = u * p.inv_z;
                p.v = i as f32 * p.inv_z;
            }
            line
        };
        let mut a = section(&self.camera, 0);
        for step in 1..=24 {
            let b = section(&self.camera, step);
            for j in 0..3 {
                let surface = if j == 1 { paper } else { Surface::Plastic };
                self.face(&[a[j], b[j], b[j + 1], a[j + 1]], surface);
            }
            for i in [0, 3] {
                let cap = |t: f32| {
                    self.camera.point(
                        [-half + 0.003, if i == 0 { -0.5 } else { 0.5 }, depth * t],
                        [0., if i == 0 { -1. } else { 1. }, 0.],
                        0.72,
                    )
                };
                self.face(
                    &[
                        a[i],
                        b[i],
                        cap(step as f32 / 12. - 1.),
                        cap((step - 1) as f32 / 12. - 1.),
                    ],
                    Surface::Plastic,
                );
            }
            a = b;
        }
    }
}

fn sample(tex: &Pixels, u: f32, v: f32, base: [f32; 3]) -> [f32; 3] {
    let w = tex.width() as usize;
    let h = tex.height() as usize;
    let x = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (l, t) = (x as usize, y as usize);
    let (fx, fy) = (x - l as f32, y - t as f32);
    let src = tex.as_bytes();
    let pixel = |x, y| &src[(y * w + x) * 4..][..4];
    let r = (l + 1).min(w - 1);
    let b = (t + 1).min(h - 1);
    let (tl, tr, bl, br) = (pixel(l, t), pixel(r, t), pixel(l, b), pixel(r, b));
    let channel = |i: usize| {
        let a = tl[i] as f32 * (1. - fx) + tr[i] as f32 * fx;
        let b = bl[i] as f32 * (1. - fx) + br[i] as f32 * fx;
        a * (1. - fy) + b * fy
    };
    let alpha = channel(3) / 255.;
    std::array::from_fn(|i| base[i] + (channel(i) - base[i]) * alpha)
}

pub(super) fn render(
    cover: &Pixels,
    spine: &Pixels,
    shell: Shell,
    angle: f32,
    resolution: u32,
) -> Pixels {
    let rotation = Rotation::model(angle, 0., false, angle == 0.);
    pose(cover, spine, shell, rotation, resolution, 0., None, None)
}

pub(super) fn pose(
    cover: &Pixels,
    spine: &Pixels,
    shell: Shell,
    rotation: Rotation,
    resolution: u32,
    opening: f32,
    prints: Option<&Inserts>,
    hit: Option<&mut Vec<[f32; 2]>>,
) -> Pixels {
    if cover.width() == 0 || cover.height() == 0 {
        return cover.clone();
    }
    let ratio = cover.width() as f32 / cover.height() as f32;
    let half = 0.5 * ratio.max(0.06);
    let d = 0.5 * shell.depth();
    let turn = opening * FRAC_PI_2;
    let height = (resolution as f32 / ratio.max(1.)).max(8.) as u32;
    let mut frame = Frame::new(shell, half, rotation, height, opening);
    let open = opening > 0.;
    frame.tray(half, d, -1., open);
    if let Some(art) = prints {
        if open && frame.camera.yaw.1 > -0.2 {
            frame.wrap(half, d, shell, &art.spread, false);
            match shell {
                Shell::Switch => frame.cartridge(half, -d + 0.005, &art.label),
                Shell::PlayStation => {
                    let visible = opening == 1. && frame.camera.yaw.1 > 0.10;
                    frame.optical_disc(half, -d + 0.005, &art.label, hit.filter(|_| visible));
                }
            }
        }
    }
    frame.camera.joint = Joint::new(turn, half, 2. * d, -turn);
    frame.hinge(half, d, turn, spine, cover, prints.map(|p| &p.back));
    if open {
        frame.inner_hinge(half, d);
    }
    frame.camera.joint = Joint::new(turn, half, 2. * d, -2. * turn);
    frame.tray(half, d, 1., open);
    let front = frame.camera.rotate(frame.camera.joint.rotate([0., 0., 1.]))[2];
    if open && front < 0.2 {
        if let Some(art) = prints {
            frame.wrap(half, d, shell, &art.spread, true);
        }
    }
    frame.finish()
}
