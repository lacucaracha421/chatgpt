//! A screen-space drag acts on the current orientation, even upside down.
#[derive(Clone, Copy)]
pub(crate) struct Rotation([f32; 4]);

impl Rotation {
    pub(crate) fn view(yaw: f32, pitch: f32) -> Self {
        let (a, b) = (yaw.to_radians() * 0.5).sin_cos();
        let (c, d) = (pitch.to_radians() * 0.5).sin_cos();
        Self([d * b, c * b, d * a, c * a])
    }
    fn unit(q: [f32; 4]) -> Self {
        let inv = q.iter().map(|v| v * v).sum::<f32>().sqrt().recip();
        Self(q.map(|v| v * inv))
    }
    pub(crate) fn drag(self, dx: f32, dy: f32) -> Self {
        let length = dx.hypot(dy);
        if length == 0. {
            return self;
        }
        let (s, c) = (length.to_radians() * 0.5).sin_cos();
        let (a, b) = (-dy * s / length, dx * s / length);
        let [w, x, y, z] = self.0;
        Self::unit([
            c * w - a * x - b * y,
            c * x + a * w + b * z,
            c * y + b * w - a * z,
            c * z + a * y - b * x,
        ])
    }
    pub(crate) fn towards(self, other: Self, t: f32) -> Self {
        let dot = self.0.iter().zip(other.0).map(|(a, b)| a * b).sum::<f32>();
        let k = if dot < 0. { -t } else { t };
        Self::unit(std::array::from_fn(|i| {
            self.0[i] * (1. - t) + other.0[i] * k
        }))
    }
    pub(super) fn axes(self) -> [[f32; 3]; 3] {
        let [w, x, y, z] = self.0;
        [
            [
                1. - 2. * (y * y + z * z),
                2. * (x * y - w * z),
                2. * (x * z + w * y),
            ],
            [
                2. * (x * y + w * z),
                1. - 2. * (x * x + z * z),
                2. * (y * z - w * x),
            ],
            [
                2. * (x * z - w * y),
                2. * (y * z + w * x),
                1. - 2. * (x * x + y * y),
            ],
        ]
    }
}

pub(crate) struct Orbit {
    pub current: Rotation,
    saved: Rotation,
    from: Rotation,
    to: Rotation,
}
impl Default for Orbit {
    fn default() -> Self {
        let start = Rotation::view(32., -9.5);
        Self {
            current: start,
            saved: start,
            from: start,
            to: start,
        }
    }
}
impl Orbit {
    pub(crate) fn begin(&mut self, opening: bool, save: bool) {
        if save {
            self.saved = self.current;
        }
        self.from = self.current;
        self.to = if opening {
            Rotation::view(-10., -3.)
        } else {
            self.saved
        };
    }
    pub(crate) fn fold(&mut self, t: f32) {
        self.current = self.from.towards(self.to, t);
    }
}
