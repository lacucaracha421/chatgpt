//! Inner hinge and circular surfaces for the optical drive tray.
use super::{Frame, Surface, Vertex};
use std::f32::consts::TAU;

impl Frame<'_> {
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

    pub(super) fn round(&mut self, center: [f32; 2], radius: f32, z: f32, color: [f32; 3]) {
        self.face(&self.circle(center, radius, z), Surface::Solid(color));
    }
}
