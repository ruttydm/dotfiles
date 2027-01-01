//! Flat-shaded low-poly solids. The world is u to the right, y up and v towards the viewer.

pub type P3 = [f32; 3];
pub type P2 = [f32; 2];

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: P3,
    pub normal: [i8; 4],
    /// Red, green and blue as on screen, then what the surface is: see [`LIT`], [`GLOW`], [`WATER`].
    pub color: [u8; 4],
}

pub const LIT: u8 = 255;
/// Shines by itself: windows, flames, magic.
pub const GLOW: u8 = 0;
/// Glitters slowly.
pub const WATER: u8 = 128;

#[derive(Default)]
pub struct Mesh {
    pub v: Vec<Vertex>,
}

pub fn rot_y(p: P3, a: f32) -> P3 {
    let (s, c) = a.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

/// Tilts `p` about a sideways axis through `j`; positive swings what hangs below it forwards.
pub fn rot_x(p: P3, a: f32, j: P3) -> P3 {
    let (y, z) = (p[1] - j[1], p[2] - j[2]);
    let (s, c) = a.sin_cos();
    [p[0], j[1] + y * c + z * s, j[2] - y * s + z * c]
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn rgb(hex: u32) -> [u8; 3] {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b]
}

pub fn scale_color(hex: u32, k: f32) -> u32 {
    let [r, g, b] = rgb(hex).map(|c| (f32::from(c) * k).round().clamp(0.0, 255.0) as u8);
    u32::from_be_bytes([0, r, g, b])
}

impl Mesh {
    /// One flat triangle. `out` says which way its front faces.
    pub fn tri(&mut self, p: [P3; 3], out: P3, color: [u8; 4]) {
        let mut n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let len = dot(n, n).sqrt();
        if len < 1e-7 {
            return;
        }
        let flip = if dot(n, out) < 0.0 { -1.0 } else { 1.0 };
        n = n.map(|x| x / len * flip);
        let normal = [(n[0] * 127.0) as i8, (n[1] * 127.0) as i8, (n[2] * 127.0) as i8, 0];
        self.v.extend(p.map(|pos| Vertex { pos, normal, color }));
    }
}

/// Places solids in the world: each is given in the pen's own space, which stands at a point, turned
/// and scaled.
pub struct Pen<'a> {
    pub mesh: &'a mut Mesh,
    at: P3,
    yaw: f32,
    scale: f32,
    kind: u8,
}

/// Leaves a solid as it is.
pub fn still(p: P3) -> P3 {
    p
}

const BOX: [&[usize]; 6] = [&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 3, 7, 6], &[3, 0, 4, 7]];

impl<'a> Pen<'a> {
    pub fn new(mesh: &'a mut Mesh) -> Pen<'a> {
        Pen { mesh, at: [0.0; 3], yaw: 0.0, scale: 1.0, kind: LIT }
    }

    pub fn at(&mut self, u: f32, y: f32, v: f32, yaw: f32, scale: f32) -> &mut Self {
        (self.at, self.yaw, self.scale, self.kind) = ([u, y, v], yaw, scale, LIT);
        self
    }

    /// Everything after this shines by itself, or stops doing so.
    pub fn glow(&mut self, on: bool) -> &mut Self {
        self.kind = if on { GLOW } else { LIT };
        self
    }

    fn place(&self, p: P3) -> P3 {
        let q = rot_y(p, self.yaw);
        [self.at[0] + q[0] * self.scale, self.at[1] + q[1] * self.scale, self.at[2] + q[2] * self.scale]
    }

    /// A convex solid from its corners and faces. Faces are turned outwards from its middle.
    pub fn solid(&mut self, corners: &[P3], faces: &[&[usize]], color: u32, bend: impl Fn(P3) -> P3) -> &mut Self {
        let mut v = [[0.0; 3]; 32];
        let n = corners.len();
        let mut mid = [0.0f32; 3];
        for (slot, p) in v.iter_mut().zip(corners) {
            *slot = self.place(bend(*p));
            for k in 0..3 {
                mid[k] += slot[k] / n as f32;
            }
        }
        let [r, g, b] = rgb(color);
        for f in faces {
            let mut centre = [0.0f32; 3];
            for &i in *f {
                for k in 0..3 {
                    centre[k] += v[i][k] / f.len() as f32;
                }
            }
            for i in 1..f.len() - 1 {
                self.mesh.tri([v[f[0]], v[f[i]], v[f[i + 1]]], sub(centre, mid), [r, g, b, self.kind]);
            }
        }
        self
    }

    pub fn block_bent(&mut self, p: P3, size: P3, color: u32, bend: impl Fn(P3) -> P3) -> &mut Self {
        let [x, y, z] = p;
        let (w, h, d) = (size[0] / 2.0, size[1], size[2] / 2.0);
        let c = [
            [x - w, y, z - d], [x + w, y, z - d], [x + w, y, z + d], [x - w, y, z + d],
            [x - w, y + h, z - d], [x + w, y + h, z - d], [x + w, y + h, z + d], [x - w, y + h, z + d],
        ];
        self.solid(&c, &BOX, color, bend)
    }

    /// A block standing on `p`, which is the middle of its underside.
    pub fn block(&mut self, p: P3, size: P3, color: u32) -> &mut Self {
        self.block_bent(p, size, color, still)
    }

    /// A tapered column from radius `r0` to `r1`; its top may lean by `lean`.
    #[allow(clippy::too_many_arguments)]
    pub fn cone_bent(&mut self, p: P3, r0: f32, r1: f32, h: f32, n: usize, color: u32, lean: P2, bend: impl Fn(P3) -> P3) -> &mut Self {
        let [x, y, z] = p;
        let n = n.min(12);
        let mut c = [[0.0; 3]; 24];
        let (mut low, mut high, mut sides) = ([0; 12], [0; 12], [[0; 4]; 12]);
        for i in 0..n {
            let (s, k) = (i as f32 / n as f32 * std::f32::consts::TAU + 0.3).sin_cos();
            c[i * 2] = [x + k * r0, y, z + s * r0];
            c[i * 2 + 1] = [x + lean[0] + k * r1, y + h, z + lean[1] + s * r1];
            (low[i], high[i]) = (i * 2, i * 2 + 1);
            let j = (i + 1) % n;
            sides[i] = [i * 2, j * 2, j * 2 + 1, i * 2 + 1];
        }
        let mut faces: [&[usize]; 14] = [&[]; 14];
        (faces[0], faces[1]) = (&low[..n], &high[..n]);
        for i in 0..n {
            faces[i + 2] = &sides[i];
        }
        self.solid(&c[..n * 2], &faces[..n + 2], color, bend)
    }

    pub fn cone(&mut self, p: P3, r0: f32, r1: f32, h: f32, n: usize, color: u32) -> &mut Self {
        self.cone_bent(p, r0, r1, h, n, color, [0.0; 2], still)
    }

    /// A pitched roof over a `w` by `d` house, `h` high.
    pub fn roof(&mut self, p: P3, w: f32, h: f32, d: f32, color: u32) -> &mut Self {
        let [x, y, z] = p;
        let (w, d) = (w / 2.0, d / 2.0);
        let c = [[x - w, y, z - d], [x + w, y, z - d], [x + w, y, z + d], [x - w, y, z + d], [x - w, y + h, z], [x + w, y + h, z]];
        self.solid(&c, &[&[0, 1, 5, 4], &[3, 2, 5, 4], &[0, 3, 4], &[1, 2, 5]], color, still)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_point_outwards() {
        let mut mesh = Mesh::default();
        Pen::new(&mut mesh).at(3.0, 1.0, -2.0, 0.7, 2.0).block([0.0; 3], [1.0; 3], 0xff8000);
        assert_eq!(mesh.v.len(), 36);
        let mid = [3.0, 2.0, -2.0];
        for v in &mesh.v {
            assert!(dot(v.normal_f(), sub(v.pos, mid)) > 0.0);
            assert_eq!(v.color, [255, 128, 0, LIT]);
        }
    }

    impl Vertex {
        fn normal_f(&self) -> P3 {
            [f32::from(self.normal[0]), f32::from(self.normal[1]), f32::from(self.normal[2])]
        }
    }
}
