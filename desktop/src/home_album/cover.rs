//! Native version of cards/packCover.ts. Coordinates use the original 640 x 973
//! print plate. Only the small Home shortcut uses a lower resolution.
use slint::{Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
type Pixels = SharedPixelBuffer<Rgba8Pixel>;

const SPOKES: [(f32, f32); 7] = [
    (136.5, 0.),
    (551.1, 0.),
    (640., 339.4),
    (640., 614.5),
    (365., 973.),
    (0., 680.2),
    (0., 322.6),
];
const HUES: [[u8; 3]; 7] = [
    [216, 69, 46],
    [47, 111, 208],
    [123, 63, 198],
    [227, 160, 28],
    [31, 151, 122],
    [207, 58, 134],
    [53, 80, 196],
];

pub(crate) enum Art<'a> {
    Thumbnail(&'a SharedPixelBuffer<Rgb8Pixel>),
    Card(&'a Pixels),
}

impl Art<'_> {
    // Fill each panel, preserving the upper third of a portrait.
    fn sample(&self, x: f32, y: f32, w: f32, h: f32) -> [u8; 3] {
        let (width, height) = match self {
            Self::Thumbnail(p) => (p.width(), p.height()),
            Self::Card(p) => (p.width(), p.height()),
        };
        let scale = (width as f32 / w).min(height as f32 / h);
        let u = ((x * scale + (width as f32 - w * scale) * 0.5) as u32).min(width - 1);
        let v = ((y * scale + (height as f32 - h * scale) * 0.3) as u32).min(height - 1);
        let i = (v * width + u) as usize;
        match self {
            Self::Thumbnail(p) => {
                let c = p.as_slice()[i];
                [c.r, c.g, c.b]
            }
            Self::Card(p) => {
                let c = p.as_slice()[i];
                [c.r, c.g, c.b]
            }
        }
    }
}

fn tint(base: u8, ink: u8) -> f32 {
    let b = base as f32 / 255.;
    let s = ink as f32 / 127.5 - 1.;
    let blend = if s < 0. {
        b * (1. - b)
    } else if b <= 0.25 {
        ((16. * b - 12.) * b + 3.) * b
    } else {
        b.sqrt() - b
    };
    base as f32 + 0.55 * 255. * s * blend
}

fn panel(i: usize, art: Option<&Art>, x: f32, y: f32) -> [u8; 3] {
    let (ax, ay) = SPOKES[i];
    let (bx, by) = SPOKES[(i + 1) % 7];
    let left = ax.min(bx).min(307.2);
    let top = ay.min(by).min(422.4);
    let w = ax.max(bx).max(307.2) - left;
    let h = ay.max(by).max(422.4) - top;
    let (u, v) = (x - left, y - top);
    let ink = HUES[i];
    let color = if let Some(photo) = art {
        photo.sample(u, v, w, h)
    } else {
        let pattern = match i % 4 {
            0 => ((y - 422.4).atan2(x - 307.2) * 20. / std::f32::consts::PI).rem_euclid(1.) < 0.33,
            1 => ((u + 9.5) % 19. - 9.5).hypot((v + 9.5) % 19. - 9.5) < 3.,
            2 => {
                ((u % 70. - 23.).abs() < 3. && (v % 70. - 24.).abs() < 20.)
                    || (((u % 70. - 23.).abs() - 12.).abs() < 3. && (v % 70. - 25.).abs() < 15.)
            }
            _ => (x + y) % 19. < 8.,
        };
        ink.map(|c| if pattern { c + (255 - c) / 6 } else { c })
    };
    let light = 0.2 * (1. - (u - w * 0.5).hypot(v - h * 0.5) / (w.max(h) * 0.6)).max(0.);
    let shade = 0.35 * (2. * v / h - 1.).max(0.);
    std::array::from_fn(|k| {
        let lit = tint(color[k], ink[k]) * (1. - light) + 255. * light;
        (lit * (1. - shade) + [5., 8., 30.][k] * shade) as u8
    })
}

fn print(photos: &[Option<Art>], x: f32, y: f32) -> [u8; 3] {
    let (dx, dy) = (x - 307.2, y - 422.4);
    if let Some(Some(first)) = photos.first() {
        // Inverse rotation of the -6 degree inset print and its two borders.
        let u = 0.994522 * dx - 0.104528 * (dy - 19.2);
        let v = 0.104528 * dx + 0.994522 * (dy - 19.2);
        let edge = u.abs().max(v.abs() - 19.);
        if edge < 192. {
            return first.sample(u + 192., v + 211., 384., 422.);
        }
        if edge < 200. {
            return [246, 241, 228];
        }
        if (202. ..206.).contains(&edge) {
            return [214, 172, 78];
        }
    }
    // The two signed edge distances select a wedge and its double keyline.
    let side = |(a, b): (f32, f32)| {
        let (u, v) = (a - 307.2, b - 422.4);
        (u * dy - v * dx) / u.hypot(v)
    };
    let mut previous = side(SPOKES[0]);
    for i in 0..7 {
        let next = side(SPOKES[(i + 1) % 7]);
        if previous >= 0. && next <= 0. {
            let d = previous.min(-next);
            if d < 2. {
                return [233, 240, 255];
            }
            if d < 6.5 {
                return [7, 10, 36];
            }
            return panel(
                i,
                photos.get(i % photos.len().max(1)).and_then(Option::as_ref),
                x,
                y,
            );
        }
        previous = next;
    }
    [7, 10, 36]
}

pub(crate) fn compose(photos: &[Option<Art>], width: u32) -> Pixels {
    let height = (width * 973 + 320) / 640;
    let mut out = Pixels::new(width, height);
    for (i, p) in out.make_mut_slice().iter_mut().enumerate() {
        let x = (i as u32 % width) as f32 + 0.5;
        let y = (i as u32 / width) as f32 + 0.5;
        let [r, g, b] = print(photos, x * 640. / width as f32, y * 973. / height as f32);
        *p = Rgba8Pixel {
            r,
            g,
            b,
            a: ((0.99 - y / height as f32) * 255. / 0.21) as u8,
        };
    }
    out
}
