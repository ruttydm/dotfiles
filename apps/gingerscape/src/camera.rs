//! A camera that looks down at a fixed tilt. It slides, zooms and turns.

use crate::geom::{P2, P3, rot_y};

/// How far it is tilted, as the sine and cosine of the angle.
const TILT: f32 = 0.66;
pub const ZOOM: std::ops::RangeInclusive<f32> = 6.0..=70.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The point on the ground in the middle.
    pub at: P2,
    /// Screen points for one step on the ground.
    pub zoom: f32,
    pub turn: f32,
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub now: View,
    pub to: View,
    /// The window, and how much of its right side the list covers.
    pub size: P2,
    pub cover: f32,
    /// Keeps everything in sight until you move it yourself.
    pub follow: bool,
}

impl Camera {
    pub fn new() -> Camera {
        let v = View { at: [0.0; 2], zoom: 18.0, turn: 0.0 };
        Camera { now: v, to: v, size: [1280.0, 800.0], cover: 0.0, follow: true }
    }

    fn mid(&self) -> P2 {
        [(self.size[0] - self.cover) / 2.0, self.size[1] / 2.0 + 14.0]
    }

    /// Where a point in the world is in the window.
    pub fn project(&self, p: P3) -> P2 {
        let (s, c) = TILT.sin_cos();
        let (v, m) = (&self.now, self.mid());
        let q = rot_y([p[0] - v.at[0], p[1], p[2] - v.at[1]], v.turn);
        [m[0] + q[0] * v.zoom, m[1] + (q[2] * s - q[1] * c) * v.zoom]
    }

    /// The point on the ground under a point in the window.
    pub fn ground(&self, p: P2) -> P2 {
        let (v, m) = (&self.now, self.mid());
        let q = rot_y([(p[0] - m[0]) / v.zoom, 0.0, (p[1] - m[1]) / (v.zoom * TILT.sin())], -v.turn);
        [q[0] + v.at[0], q[2] + v.at[1]]
    }

    /// The same as [`Self::project`], as rows for the shader: to the sides, up and depth.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        let (s, c) = TILT.sin_cos();
        let (v, m, [w, h]) = (&self.now, self.mid(), self.size);
        let (ts, tc) = v.turn.sin_cos();
        // The turned axes, each as what it takes from u, y and v.
        let side = [tc, 0.0, ts];
        let deep = [-ts, 0.0, tc];
        let down: P3 = [deep[0] * s, -c, deep[2] * s];
        let close: P3 = [deep[0] * c, s, deep[2] * c];
        let row = |a: P3, k: f32, add: f32| {
            let off = a[0] * v.at[0] + a[2] * v.at[1];
            [a[0] * k, a[1] * k, a[2] * k, add - off * k]
        };
        [
            row(side, 2.0 * v.zoom / w, 2.0 * m[0] / w - 1.0),
            row(down, -2.0 * v.zoom / h, 1.0 - 2.0 * m[1] / h),
            row(close, -1.0 / 1200.0, 0.5),
        ]
    }

    /// Shows the box `b` (left, top, right, bottom on the ground).
    pub fn fit(&mut self, b: [f32; 4]) {
        if b[0] > b[2] {
            return;
        }
        let at = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        let (mut x, mut y) = (1.0f32, 1.0f32);
        for p in [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]] {
            let q = rot_y([p[0] - at[0], 0.0, p[1] - at[1]], self.to.turn);
            (x, y) = (x.max(q[0].abs()), y.max(q[2].abs() * TILT.sin()));
        }
        let zoom = ((self.size[0] - self.cover - 170.0) / 2.0 / x).min((self.size[1] - 250.0) / 2.0 / y);
        self.to = View { at, zoom: zoom.clamp(*ZOOM.start(), 34.0), turn: self.to.turn };
    }

    /// Moves the ground by this many window points, as if you held it.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let a = self.ground([0.0, 0.0]);
        let b = self.ground([dx, dy]);
        for k in 0..2 {
            self.now.at[k] -= b[k] - a[k];
            self.to.at[k] = self.now.at[k];
        }
        self.follow = false;
    }

    /// Zooms by `k`, keeping what is under the pointer there.
    pub fn zoom(&mut self, k: f32, p: P2, at_once: bool) {
        let under = self.ground(p);
        let keep = self.now;
        self.now.zoom = (if at_once { keep.zoom } else { self.to.zoom } * k).clamp(*ZOOM.start(), *ZOOM.end());
        let moved = self.ground(p);
        for i in 0..2 {
            self.now.at[i] += under[i] - moved[i];
        }
        self.to = self.now;
        if !at_once {
            self.now = keep;
        }
        self.follow = false;
    }

    /// Glides on for `dt` seconds; true while there is further to go.
    pub fn glide(&mut self, dt: f32) -> bool {
        let (n, t) = (&mut self.now, &self.to);
        if n == t {
            return false;
        }
        let k = 1.0 - (-dt * 9.0).exp();
        n.zoom += (t.zoom - n.zoom) * k;
        n.turn += (t.turn - n.turn) * k;
        n.at[0] += (t.at[0] - n.at[0]) * k;
        n.at[1] += (t.at[1] - n.at[1]) * k;
        let left = (n.at[0] - t.at[0]).hypot(n.at[1] - t.at[1]) * t.zoom + (n.zoom - t.zoom).abs() * 20.0 + (n.turn - t.turn).abs() * 400.0;
        if left < 0.3 {
            *n = *t;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: P2, b: P2) {
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.02, "{a:?} {b:?}");
    }

    #[test]
    fn the_shader_and_the_labels_agree() {
        let mut c = Camera::new();
        c.now = View { at: [3.0, -7.0], zoom: 21.0, turn: 0.8 };
        (c.size, c.cover) = ([1000.0, 700.0], 300.0);
        for p in [[0.0, 0.0, 0.0], [5.0, 2.0, -3.0], [-9.0, 1.0, 4.0]] {
            let r = c.rows().map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
            near([(r[0] + 1.0) * 500.0, (1.0 - r[1]) * 350.0], c.project(p));
            assert!((0.0..1.0).contains(&r[2]));
        }
        near(c.ground(c.project([5.0, 0.0, -3.0])), [5.0, -3.0]);
    }

    #[test]
    fn zooming_keeps_the_place_under_the_pointer() {
        let mut c = Camera::new();
        let p = [300.0, 200.0];
        let under = c.ground(p);
        c.zoom(1.5, p, true);
        near(c.ground(p), under);
        c.zoom(0.5, p, false);
        while c.glide(0.016) {}
        near(c.ground(p), under);
        c.pan(40.0, -25.0);
        near(c.ground([340.0, 175.0]), under);
    }

    #[test]
    fn a_fitted_map_is_inside_the_free_part_of_the_window() {
        let mut c = Camera::new();
        (c.size, c.cover) = ([1200.0, 800.0], 320.0);
        c.to.turn = 0.6;
        c.fit([-20.0, -10.0, 14.0, 22.0]);
        c.now = c.to;
        for p in [[-20.0, -10.0], [14.0, -10.0], [14.0, 22.0], [-20.0, 22.0]] {
            let [x, y] = c.project([p[0], 0.0, p[1]]);
            assert!((0.0..880.0).contains(&x) && (0.0..800.0).contains(&y), "{x} {y}");
        }
    }
}
