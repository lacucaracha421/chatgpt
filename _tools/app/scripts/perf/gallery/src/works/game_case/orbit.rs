//! The camera stays at a fixed elevation as a cover turns from front to back.
#[derive(Clone, Copy)]
pub(crate) struct Rotation {
    yaw: f32,
    pitch: f32,
}

impl Rotation {
    pub(crate) fn view(yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch }
    }

    pub(crate) fn model(yaw: f32, opening: f32, book: bool, level: bool) -> Self {
        let (closed, open) = if book {
            (-0.09_f32.to_degrees(), -8.)
        } else {
            (-9.5, -3.)
        };
        let pitch = if level {
            0.
        } else {
            closed + (open - closed) * opening
        };
        Self::view(yaw, pitch)
    }

    pub(super) fn axes(self) -> [[f32; 3]; 3] {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (p, q) = self.pitch.to_radians().sin_cos();
        [[c, 0., s], [p * s, q, -p * c], [-q * s, p, q * c]]
    }
}
