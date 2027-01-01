//! The time of day, and snow.

use crate::camera::Camera;
use crate::geom::{Mesh, Pen};
use crate::rng::cell;

/// The light's colour, and how dark it is, from 0 by day to 1 at night.
type Light = ([f32; 3], f32);

/// Hour, light. It is never too dark to see who is doing what.
const DAY: [(f32, Light); 9] = [
    (0.0, ([0.50, 0.57, 0.80], 1.0)),
    (6.2, ([0.52, 0.58, 0.80], 1.0)),
    (7.6, ([0.86, 0.76, 0.80], 0.55)),
    (9.0, ([1.02, 0.98, 0.94], 0.0)),
    (15.0, ([1.02, 1.0, 0.98], 0.0)),
    (16.6, ([1.06, 0.92, 0.76], 0.15)),
    (17.8, ([0.82, 0.68, 0.76], 0.6)),
    (19.5, ([0.52, 0.58, 0.80], 1.0)),
    (24.0, ([0.50, 0.57, 0.80], 1.0)),
];

pub fn light(hour: f32) -> Light {
    let h = hour.rem_euclid(24.0);
    let i = DAY.iter().rposition(|d| d.0 <= h).unwrap_or(0).min(DAY.len() - 2);
    let ((a, x), (b, y)) = (DAY[i], DAY[i + 1]);
    let k = (h - a) / (b - a);
    let mix = |p: f32, q: f32| p + (q - p) * k;
    ([mix(x.0[0], y.0[0]), mix(x.0[1], y.0[1]), mix(x.0[2], y.0[2])], mix(x.1, y.1))
}

/// Falling flakes over what the camera sees.
pub fn snow(mesh: &mut Mesh, camera: &Camera, t: f64) {
    let mut pen = Pen::new(mesh);
    let [w, h] = camera.size;
    for i in 0..150 {
        let r = |k| cell(i, k, 77);
        let fall = ((t * (0.05 + f64::from(r(1)) * 0.06)) + f64::from(r(2))).fract() as f32;
        let drift = (t as f32 * 0.7 + i as f32).sin() * 8.0;
        let [u, v] = camera.ground([r(3) * w + drift, r(4) * h]);
        pen.at(u, (1.0 - fall) * 7.0, v, 0.0, 1.0).glow(true).block([0.0; 3], [0.09, 0.09, 0.09], 0xf4f8fb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_bright_and_midnight_still_readable() {
        assert_eq!(light(12.0).1, 0.0);
        let (c, night) = light(0.5);
        assert!(night > 0.99 && c.iter().all(|c| *c >= 0.5));
        assert!((light(23.99).0[0] - light(0.0).0[0]).abs() < 0.01);
    }
}
