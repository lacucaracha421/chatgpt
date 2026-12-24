//! A small premultiplied canvas with the blend modes used by cards.css.
use super::Pixels;
use slint::Rgba8Pixel;
use swash::zeno::{Command, Mask, Style};

pub(super) type Color = [f32; 3];
type Cell = [f32; 4];

pub(super) fn rgb(hex: u32) -> Color {
    [hex >> 16, hex >> 8, hex].map(|c| (c & 255) as f32 / 255.)
}
pub(super) fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn span<T: Copy>(stops: &[(f32, T)], t: f32) -> (T, T, f32) {
    let last = stops[stops.len() - 1];
    if t <= stops[0].0 {
        return (stops[0].1, stops[0].1, 0.);
    }
    for pair in stops.windows(2) {
        if t < pair[1].0 {
            return (
                pair[0].1,
                pair[1].1,
                (t - pair[0].0) / (pair[1].0 - pair[0].0),
            );
        }
    }
    (last.1, last.1, 0.)
}
pub(super) fn ramp(stops: &[(f32, Color)], t: f32) -> Color {
    let (a, b, t) = span(stops, t);
    mix(a, b, t)
}
pub(super) fn level(stops: &[(f32, f32)], t: f32) -> f32 {
    let (a, b, t) = span(stops, t);
    a + (b - a) * t
}

/// Position along a CSS `linear-gradient(angle)` in a `w` x `h` box.
pub(super) fn css_angle(angle: f32, w: f32, h: f32, x: f32, y: f32) -> f32 {
    let (sin, cos) = angle.to_radians().sin_cos();
    let length = (w * sin).abs() + (h * cos).abs();
    ((x - w * 0.5) * sin - (y - h * 0.5) * cos) / length + 0.5
}
/// Position along a CSS `radial-gradient(circle)` that reaches the far corner.
pub(super) fn css_radial(at: (f32, f32), w: f32, h: f32, x: f32, y: f32) -> f32 {
    let far = (w * at.0.max(1. - at.0)).hypot(h * at.1.max(1. - at.1));
    (x - w * at.0).hypot(y - h * at.1) / far
}
/// Distance to the edge of a rounded box, positive inside.
pub(super) fn inside(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let u = (x - w * 0.5).abs() - w * 0.5 + r;
    let v = (y - h * 0.5).abs() - h * 0.5 + r;
    r - u.max(0.).hypot(v.max(0.)) - u.max(v).min(0.)
}

#[derive(Clone, Copy)]
pub(super) enum Blend {
    Overlay,
    SoftLight,
    Dodge,
    Screen,
    Multiply,
}
impl Blend {
    fn mix(self, b: f32, s: f32) -> f32 {
        match self {
            Self::Multiply => b * s,
            Self::Screen => b + s - b * s,
            Self::Overlay if b <= 0.5 => 2. * b * s,
            Self::Overlay => 1. - 2. * (1. - b) * (1. - s),
            Self::Dodge if b <= 0. => 0.,
            Self::Dodge => (b / (1. - s).max(1e-4)).min(1.),
            Self::SoftLight if s <= 0.5 => b - (1. - 2. * s) * b * (1. - b),
            Self::SoftLight => {
                let d = if b <= 0.25 {
                    ((16. * b - 12.) * b + 4.) * b
                } else {
                    b.sqrt()
                };
                b + (2. * s - 1.) * (d - b)
            }
        }
    }
}

pub(super) struct Canvas {
    w: u32,
    h: u32,
    cells: Vec<Cell>,
}

impl Canvas {
    pub(super) fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            cells: vec![[0.; 4]; (w * h) as usize],
        }
    }
    pub(super) fn cells(&self) -> impl Iterator<Item = &Cell> {
        self.cells.iter()
    }
    fn each(&mut self, mut f: impl FnMut(f32, f32, &mut Cell)) {
        for (y, row) in self.cells.chunks_exact_mut(self.w as usize).enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                f(x as f32 + 0.5, y as f32 + 0.5, cell);
            }
        }
    }
    /// Replace every cell with an even alpha.
    pub(super) fn fill(&mut self, alpha: f32, mut color: impl FnMut(f32, f32) -> Color) {
        self.each(|x, y, cell| {
            let [r, g, b] = color(x, y);
            *cell = [r * alpha, g * alpha, b * alpha, alpha];
        });
    }
    /// Blend a color and its alpha over an opaque canvas.
    pub(super) fn blend(&mut self, mode: Blend, mut source: impl FnMut(f32, f32) -> (Color, f32)) {
        self.each(|x, y, cell| {
            let (color, alpha) = source(x, y);
            if alpha > 0. {
                for i in 0..3 {
                    cell[i] += (mode.mix(cell[i], color[i]) - cell[i]) * alpha;
                }
            }
        });
    }
    /// Lay a color over the canvas, adding coverage where it was clear.
    pub(super) fn over(&mut self, mut source: impl FnMut(f32, f32) -> (Color, f32)) {
        self.each(|x, y, cell| {
            let (color, alpha) = source(x, y);
            if alpha > 0. {
                for i in 0..3 {
                    cell[i] = color[i] * alpha + cell[i] * (1. - alpha);
                }
                cell[3] = alpha + cell[3] * (1. - alpha);
            }
        });
    }
    /// Lay down black with the given alpha, cell by cell.
    pub(super) fn shadow(&mut self, mut alpha: impl FnMut() -> f32) {
        self.each(|_, _, cell| *cell = [0., 0., 0., alpha()]);
    }
    pub(super) fn round(&mut self, radius: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        self.each(|x, y, cell| {
            let a = (inside(x, y, w, h, radius) + 0.5).clamp(0., 1.);
            *cell = cell.map(|c| c * a);
        });
    }
    pub(super) fn erase(&mut self, mut amount: impl FnMut(f32, f32) -> f32) {
        self.each(|x, y, cell| {
            let keep = 1. - amount(x, y);
            *cell = cell.map(|c| c * keep);
        });
    }
    pub(super) fn clear_above(&mut self, y: u32) {
        self.cells[..(y * self.w) as usize].fill([0.; 4]);
    }

    /// Draw another canvas at an offset. `mask` uses this canvas's coordinates.
    pub(super) fn draw(
        &mut self,
        other: &Self,
        left: i32,
        top: i32,
        mask: impl Fn(f32, f32) -> f32,
    ) {
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let (u, v) = (x - left, y - top);
                if u < 0 || v < 0 || u >= other.w as i32 || v >= other.h as i32 {
                    continue;
                }
                let source = other.cells[(v as u32 * other.w + u as u32) as usize];
                if source[3] <= 0. {
                    continue;
                }
                let m = mask(x as f32 + 0.5, y as f32 + 0.5);
                let cell = &mut self.cells[(y as u32 * self.w + x as u32) as usize];
                for i in 0..4 {
                    cell[i] = source[i] * m + cell[i] * (1. - source[3] * m);
                }
            }
        }
    }

    /// Paint a path given in canvas pixels.
    pub(super) fn path<'a>(
        &mut self,
        path: &[Command],
        style: impl Into<Style<'a>>,
        alpha: f32,
        color: impl Fn(f32, f32) -> Color,
    ) {
        let (mask, at) = Mask::new(path).style(style).render();
        for row in 0..at.height as i32 {
            for col in 0..at.width as i32 {
                let (x, y) = (at.left + col, at.top + row);
                if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                    continue;
                }
                let a = mask[(row * at.width as i32 + col) as usize] as f32 / 255. * alpha;
                if a <= 0. {
                    continue;
                }
                let color = color(x as f32 + 0.5, y as f32 + 0.5);
                let cell = &mut self.cells[(y as u32 * self.w + x as u32) as usize];
                for i in 0..3 {
                    cell[i] = color[i] * a + cell[i] * (1. - a);
                }
                cell[3] = a + cell[3] * (1. - a);
            }
        }
    }

    /// Fill a box with a print, like `object-fit: cover` at 50% 24%.
    pub(super) fn cover(&mut self, art: &Pixels, area: (u32, u32, u32, u32)) {
        let (left, top, w, h) = area;
        let scale = (art.width() as f32 / w as f32).min(art.height() as f32 / h as f32);
        let (sw, sh) = (w as f32 * scale, h as f32 * scale);
        let sx = (art.width() as f32 - sw) * 0.5;
        let sy = (art.height() as f32 - sh) * 0.24;
        let print = resample(art, (sx, sy, sw, sh), w, h);
        for y in 0..h {
            for x in 0..w {
                let mut c = print.cells[(y * w + x) as usize];
                c[3] = 1.;
                self.cells[((y + top) * self.w + x + left) as usize] = c;
            }
        }
    }

    pub(super) fn half(&self) -> Self {
        let mut out = Self::new(self.w / 2, self.h / 2);
        for y in 0..out.h {
            for x in 0..out.w {
                let mut sum = [0.; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let cell = self.cells[((y * 2 + dy) * self.w + x * 2 + dx) as usize];
                    for i in 0..4 {
                        sum[i] += cell[i] * 0.25;
                    }
                }
                out.cells[(y * out.w + x) as usize] = sum;
            }
        }
        out
    }

    /// Premultiplied pixels for `Image::from_rgba8_premultiplied`.
    pub(super) fn pixels(&self) -> Pixels {
        let mut out = Pixels::new(self.w, self.h);
        for (pixel, cell) in out.make_mut_slice().iter_mut().zip(&self.cells) {
            let [r, g, b, a] = cell.map(|c| (c.clamp(0., 1.) * 255. + 0.5) as u8);
            *pixel = Rgba8Pixel::new(r.min(a), g.min(a), b.min(a), a);
        }
        out
    }
}

/// Scale part of a straight-alpha picture. Averages when shrinking, so thin
/// lines and hair do not alias, and interpolates when enlarging.
pub(super) fn resample(art: &Pixels, area: (f32, f32, f32, f32), w: u32, h: u32) -> Canvas {
    let (sx, sy, sw, sh) = area;
    let weights = |start: f32, length: f32, count: u32, limit: u32| -> Vec<(usize, Vec<f32>)> {
        let step = length / count as f32;
        let reach = step.max(1.);
        (0..count)
            .map(|i| {
                let center = start + (i as f32 + 0.5) * step - 0.5;
                let first = (center - reach).ceil().max(0.) as usize;
                let first = first.min(limit as usize - 1);
                let last =
                    ((center + reach).floor().max(0.) as usize).clamp(first, limit as usize - 1);
                let mut row: Vec<f32> = (first..=last)
                    .map(|p| (1. - (p as f32 - center).abs() / reach).max(0.))
                    .collect();
                let sum: f32 = row.iter().sum();
                if sum > 0. {
                    row.iter_mut().for_each(|v| *v /= sum);
                } else {
                    row[0] = 1.;
                }
                (first, row)
            })
            .collect()
    };
    let columns = weights(sx, sw, w, art.width());
    let rows = weights(sy, sh, h, art.height());
    let source = art.as_slice();
    let stride = art.width() as usize;
    let (from, to) = (rows[0].0, rows.last().map_or(0, |(f, r)| f + r.len()));
    let mut middle = vec![[0f32; 4]; w as usize * (to - from)];
    for y in from..to {
        for (x, (first, row)) in columns.iter().enumerate() {
            let mut sum = [0.; 4];
            for (i, weight) in row.iter().enumerate() {
                let p = source[y * stride + first + i];
                let a = p.a as f32 / 255. * weight;
                sum[0] += p.r as f32 / 255. * a;
                sum[1] += p.g as f32 / 255. * a;
                sum[2] += p.b as f32 / 255. * a;
                sum[3] += a;
            }
            middle[(y - from) * w as usize + x] = sum;
        }
    }
    let mut out = Canvas::new(w, h);
    for (y, (first, row)) in rows.iter().enumerate() {
        for x in 0..w as usize {
            let mut sum = [0.; 4];
            for (i, weight) in row.iter().enumerate() {
                let c = middle[(first - from + i) * w as usize + x];
                for k in 0..4 {
                    sum[k] += c[k] * weight;
                }
            }
            out.cells[y * w as usize + x] = sum;
        }
    }
    out
}
