//! Everything that stands still: plants, houses and what people work at.

use crate::geom::{P2, P3, Pen, rot_y};
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    Pine,
    Oak,
    SnowPine,
    Amber,
    Cactus,
    Palm,
    Shroom,
    Stone,
    Hay,
    Fern,
    Crystal,
    Column,
    Cypress,
    Blossom,
    Birch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Gable,
    Cone,
    Dome,
    Crenel,
    Flat,
}

/// What a project's land looks like. It is the same on every map, so it is what you recognise.
pub struct Biome {
    pub ground: [u32; 2],
    pub plants: &'static [Plant],
    pub roof: Roof,
    pub roof_color: u32,
    pub wall: u32,
    pub ore: u32,
}

use Plant::*;

pub const BIOMES: [Biome; 16] = [
    Biome { ground: [0xcfae70, 0xc4a061], plants: &[Cactus, Palm], roof: Roof::Dome, roof_color: 0x3f7fb0, wall: 0xe0c48e, ore: 0x4fb0c9 },
    Biome { ground: [0x6f9a78, 0x7f8fb0], plants: &[Shroom, Shroom, Oak], roof: Roof::Cone, roof_color: 0xb8459a, wall: 0xe6dcc8, ore: 0xd660b8 },
    Biome { ground: [0xb08c42, 0xa67d38], plants: &[Amber, Amber, Pine], roof: Roof::Crenel, roof_color: 0xc8622d, wall: 0xa29c90, ore: 0xd98a3a },
    Biome { ground: [0x8c9a86, 0x98a392], plants: &[Pine, Stone], roof: Roof::Gable, roof_color: 0x48648a, wall: 0xc4c2b8, ore: 0x9fc4e0 },
    Biome { ground: [0xa3c04e, 0x94b544], plants: &[Oak, Hay], roof: Roof::Gable, roof_color: 0xb5482f, wall: 0xead9b0, ore: 0xe0c050 },
    Biome { ground: [0x3d8a4e, 0x347c48], plants: &[Palm, Fern], roof: Roof::Cone, roof_color: 0xc9a24a, wall: 0x8a6238, ore: 0x58d08a },
    Biome { ground: [0xe2e8ee, 0xd3dde6], plants: &[SnowPine, SnowPine, Crystal], roof: Roof::Gable, roof_color: 0x5a86b4, wall: 0x9a7a58, ore: 0x9fe0f0 },
    Biome { ground: [0xb9b08c, 0xaaa480], plants: &[Column, Cypress], roof: Roof::Flat, roof_color: 0xd8d2c0, wall: 0xe4dfd0, ore: 0xf1c453 },
    Biome { ground: [0xe3b7bd, 0xd7a7b2], plants: &[Blossom, Blossom, Stone], roof: Roof::Flat, roof_color: 0x3d4a66, wall: 0xf1e7dc, ore: 0xff8fa8 },
    Biome { ground: [0x5c5558, 0x6a5f5c], plants: &[Stone, Crystal], roof: Roof::Crenel, roof_color: 0x8f2f2a, wall: 0x4c484c, ore: 0xff7a3c },
    Biome { ground: [0xc9a0d8, 0xb78fcb], plants: &[Blossom, Shroom], roof: Roof::Dome, roof_color: 0x6a4fb0, wall: 0xeadff2, ore: 0xb98cff },
    Biome { ground: [0x86b8a0, 0x79ab96], plants: &[Birch, Fern], roof: Roof::Gable, roof_color: 0x2f7f78, wall: 0xe9e6da, ore: 0x58d0c0 },
    Biome { ground: [0xd9804a, 0xcc7340], plants: &[Cactus, Stone], roof: Roof::Flat, roof_color: 0x7a3a24, wall: 0xe8a46a, ore: 0x55c0b0 },
    Biome { ground: [0xdcc25a, 0xd0b44c], plants: &[Hay, Birch, Oak], roof: Roof::Cone, roof_color: 0x7c5a30, wall: 0xf0e2b8, ore: 0xd06040 },
    Biome { ground: [0x4f7f9a, 0x46738e], plants: &[Crystal, Cypress], roof: Roof::Dome, roof_color: 0xe0b848, wall: 0xcfdbe6, ore: 0x7fe0ff },
    Biome { ground: [0x6b8a35, 0x5f7d2f], plants: &[Birch, Pine], roof: Roof::Crenel, roof_color: 0x3a6b3a, wall: 0xb0a88c, ore: 0xa0e060 },
];

pub fn plant(s: &mut Pen, kind: Plant, [u, y, v]: P3, size: f32, r: f32) {
    s.at(u, y, v, r * 6.0, size);
    let o = |y: f32| [0.0, y, 0.0];
    match kind {
        Pine => {
            s.cone(o(0.0), 0.22, 0.15, 1.3, 5, 0x6a4526).cone(o(0.9), 1.05, 0.35, 1.1, 7, 0x2f6a34);
            s.cone(o(1.8), 0.8, 0.2, 1.0, 7, 0x367a3b).cone(o(2.6), 0.55, 0.0, 1.0, 7, 0x3f8a44);
        }
        Oak => {
            s.cone(o(0.0), 0.22, 0.15, 1.3, 5, 0x6a4526).cone(o(1.1), 0.55, 1.1, 0.6, 7, 0x47852f);
            s.cone(o(1.7), 1.1, 0.95, 0.5, 7, 0x4f9336).cone(o(2.2), 0.95, 0.3, 0.6, 7, 0x5aa23e);
        }
        SnowPine => {
            s.cone(o(0.0), 0.2, 0.15, 1.0, 5, 0x5b4030).cone(o(0.7), 1.0, 0.4, 1.0, 7, 0x4d7a68);
            s.cone(o(1.3), 0.85, 0.25, 0.9, 7, 0xdbe7ec).cone(o(2.1), 0.55, 0.0, 1.0, 7, 0xf2f7fa);
        }
        Amber | Blossom => {
            let c = if kind == Amber { [0x5b3a1e, 0xb9541f, 0xd0702a, 0xe39a3c] } else { [0x5b4038, 0xe07f9c, 0xf09fb6, 0xfbc4d0] };
            s.cone(o(0.0), 0.2, 0.15, 1.3, 5, c[0]).cone(o(1.0), 0.5, 1.05, 0.6, 7, c[1]);
            s.cone(o(1.6), 1.05, 0.85, 0.5, 7, c[2]).cone(o(2.1), 0.85, 0.25, 0.6, 7, c[3]);
        }
        Birch => {
            s.cone(o(0.0), 0.13, 0.1, 1.9, 6, 0xe9e6dc).block([0.0, 0.7, 0.0], [0.28, 0.07, 0.28], 0x4a463e);
            s.cone(o(1.4), 0.4, 0.75, 0.6, 7, 0x8fb848).cone(o(2.0), 0.75, 0.6, 0.6, 7, 0xa2c958).cone(o(2.6), 0.6, 0.1, 0.7, 7, 0xb5d86a);
        }
        Cactus => {
            s.cone(o(0.0), 0.25, 0.22, 1.7, 6, 0x4b8a4a).cone([0.5, 0.7, 0.0], 0.15, 0.15, 0.75, 5, 0x56984f);
            s.block([0.3, 0.7, 0.0], [0.5, 0.2, 0.2], 0x4b8a4a).cone([-0.45, 0.5, 0.0], 0.14, 0.14, 0.6, 5, 0x56984f);
            s.block([-0.28, 0.5, 0.0], [0.4, 0.2, 0.2], 0x4b8a4a);
        }
        Palm => {
            s.cone_bent(o(0.0), 0.2, 0.13, 2.1, 5, 0x8a6238, [0.25, 0.0], |p| p);
            for i in 0..6 {
                let (t, c) = (i as f32 * 1.047).sin_cos();
                let leaf = [
                    [0.25, 2.1, 0.0], [0.25 + c * 0.8 - t * 0.22, 2.35, t * 0.8 + c * 0.22], [0.25 + c * 1.5, 1.75, t * 1.5],
                    [0.25 + c * 0.8 + t * 0.22, 2.35, t * 0.8 - c * 0.22], [0.25 + c * 0.7, 2.1, t * 0.7],
                ];
                s.solid(&leaf, &[&[0, 1, 2, 3], &[0, 1, 4], &[1, 2, 4], &[2, 3, 4], &[3, 0, 4]], 0x3f9a4c, |p| p);
            }
        }
        Shroom => {
            let c = if r > 0.5 { [0xd1467a, 0xde5c8c] } else { [0x8a5fc0, 0x9a72cf] };
            s.cone(o(0.0), 0.28, 0.2, 1.1, 7, 0xefe6d2).cone(o(1.0), 0.95, 0.75, 0.25, 9, c[0]).cone(o(1.25), 0.75, 0.15, 0.5, 9, c[1]);
            s.cone([0.3, 1.45, 0.35], 0.13, 0.1, 0.1, 5, 0xffffff).cone([-0.3, 1.45, 0.3], 0.1, 0.08, 0.1, 5, 0xffffff);
        }
        Stone => {
            s.cone_bent(o(0.0), 0.7, 0.4, 0.7, 6, 0x8b8a84, [0.1, 0.0], |p| p).cone([0.7, 0.0, 0.2], 0.35, 0.18, 0.4, 5, 0x7d7c76);
        }
        Hay => {
            s.cone(o(0.0), 0.6, 0.65, 0.5, 8, 0xd8b24a).cone(o(0.5), 0.65, 0.1, 0.6, 8, 0xe4c25c);
        }
        Fern => {
            for i in 0..5 {
                let (t, c) = (i as f32 * 1.256).sin_cos();
                s.cone_bent([c * 0.25, 0.0, t * 0.25], 0.22, 0.0, 0.9, 4, 0x4aa65a, [c * 0.5, t * 0.5], |p| p);
            }
        }
        Crystal => {
            s.cone_bent(o(0.0), 0.3, 0.0, 1.6, 5, 0x8fd4ee, [0.15, 0.0], |p| p);
            s.cone_bent([0.35, 0.0, 0.1], 0.2, 0.0, 0.9, 5, 0xb5e6f7, [0.25, 0.0], |p| p);
            s.cone_bent([-0.3, 0.0, 0.15], 0.18, 0.0, 0.7, 5, 0xa2dcf2, [-0.2, 0.0], |p| p);
        }
        Column => {
            s.block(o(0.0), [0.8, 0.2, 0.8], 0xd6d0bd).cone(o(0.2), 0.28, 0.24, 1.0 + r * 1.3, 8, 0xe9e4d5);
            if r > 0.5 {
                s.block(o(1.2 + r * 1.3), [0.75, 0.2, 0.75], 0xd6d0bd);
            }
        }
        Cypress => {
            s.cone(o(0.0), 0.15, 0.12, 0.5, 5, 0x5b4030).cone(o(0.4), 0.35, 0.5, 0.8, 7, 0x3a6b48).cone(o(1.2), 0.5, 0.0, 2.0, 7, 0x447a53);
        }
    }
}

fn top(s: &mut Pen, b: &Biome, r: &mut Rng, at: P3, w: f32, d: f32) {
    let ([x, y, z], q) = (at, w.min(d));
    match b.roof {
        Roof::Gable => {
            s.roof(at, w + 0.5, 0.9 + q * 0.15, d + 0.5, b.roof_color);
        }
        Roof::Cone => {
            s.cone(at, w.hypot(d) * 0.56, 0.05, 1.5 + r.f() * 0.4, 8, b.roof_color);
        }
        Roof::Dome => {
            s.cone(at, q * 0.52, q * 0.42, q * 0.25, 9, b.roof_color).cone([x, y + q * 0.25, z], q * 0.42, 0.05, q * 0.3, 9, b.roof_color);
            s.cone([x, y + q * 0.55, z], 0.05, 0.02, 0.4, 4, 0xf1c453);
        }
        Roof::Crenel => {
            for i in -1..=1 {
                for k in [-1.0, 1.0] {
                    s.block([x + i as f32 * w * 0.4, y, z + k * (d / 2.0 - 0.12)], [w * 0.2, 0.35, 0.24], b.wall);
                }
            }
            s.block(at, [w * 0.55, 0.5, d * 0.5], b.roof_color);
        }
        Roof::Flat => {
            s.block(at, [w + 0.5, 0.22, d + 0.5], b.roof_color).roof([x, y + 0.22, z], w + 0.4, 0.55, d + 0.4, b.roof_color);
        }
    }
}

fn walls(s: &mut Pen, b: &Biome, [x, z]: P2, w: f32, h: f32, d: f32) {
    if b.roof == Roof::Cone || b.roof == Roof::Dome && w < 2.0 {
        s.cone([x, 0.0, z], w.min(d) * 0.58, w.min(d) * 0.52, h, 9, b.wall);
    } else {
        s.block([x, 0.0, z], [w, h, d], b.wall);
    }
    if b.roof == Roof::Flat {
        for i in [-0.45, -0.15, 0.15, 0.45] {
            s.cone([x + i * w, 0.0, z + d / 2.0 + 0.12], 0.1, 0.09, h, 6, 0xf5f1e6);
        }
    }
}

/// A house for a town's level, 1 (a tent) to 5 (with a tower). Lit windows go in `lights`.
pub fn house(s: &mut Pen, b: &Biome, [u, y, v]: P3, seed: &str, level: u8, lit: bool, lights: &mut Vec<[f32; 4]>) {
    let mut r = Rng::new(seed);
    let big = level > 3;
    let more = if big { 0.8 } else { 0.0 };
    let w = 1.7 + r.f() * 0.8 + more;
    let d = 1.6 + r.f() * 0.5;
    let h = 1.2 + r.f() * 0.5 + if big { 0.7 } else { 0.0 };
    let yaw = 0.1 + r.f() * 0.75;
    let size = if level > 4 { 0.95 } else { 0.85 };
    s.at(u, y, v, yaw, size);
    let mut shine = |p: P3| {
        if lit {
            let q = rot_y(p, yaw);
            lights.push([u + q[0] * size, y + q[1] * size, v + q[2] * size, 2.6]);
        }
    };
    if level < 2 {
        s.roof([0.0; 3], 1.7, 1.35, 1.7, b.roof_color).block([0.0, 0.0, 0.84], [0.4, 0.75, 0.05], 0x2b2018);
        return shine([0.0, 0.5, 1.2]);
    }
    let wing = r.f() < 0.55 || big;
    let tower = level > 4 || (level > 2 && r.f() < 0.35);
    walls(s, b, [0.0, 0.0], w, h, d);
    top(s, b, &mut r, [0.0, h, 0.0], w, d);
    if wing {
        let (a, side) = (w * 0.62, if r.f() < 0.5 { -1.0 } else { 1.0 });
        let x = side * (w * 0.5 + a * 0.42);
        walls(s, b, [x, 0.25], a, h * 0.68, d * 0.8);
        top(s, b, &mut r, [x, h * 0.68, 0.25], a, d * 0.8);
    }
    let front = if b.roof == Roof::Cone { w.min(d) * 0.55 } else { d / 2.0 };
    let window = if lit { 0xffd88a } else { 0x5a5548 };
    s.block([-0.2, 0.0, front + 0.04], [0.45, 0.85, 0.08], 0x4a2f1a);
    s.glow(lit).block([0.42, 0.55, front + 0.03], [0.34, 0.36, 0.08], window).glow(false);
    shine([0.42, 0.7, front + 0.5]);
    if tower {
        let x = (if r.f() < 0.5 { -1.0 } else { 1.0 }) * w * 0.5;
        let th = h + 1.3 + r.f() * 1.1 + if level > 4 { 0.8 } else { 0.0 };
        let z = -d * 0.4;
        s.cone([x, 0.0, z], 0.62, 0.55, th, 8, b.wall).cone([x, th, z], 0.78, 0.74, 0.25, 8, b.wall);
        if matches!(b.roof, Roof::Dome | Roof::Flat) {
            s.cone([x, th + 0.25, z], 0.6, 0.1, 0.7, 8, b.roof_color);
        } else {
            s.cone([x, th + 0.25, z], 0.78, 0.0, 1.4, 8, b.roof_color);
        }
        s.glow(lit).block([x, th * 0.7, z + 0.57], [0.22, 0.4, 0.06], window).glow(false);
    } else if r.f() < 0.6 {
        s.block([w * 0.28, h, -d * 0.15], [0.32, 1.1, 0.32], 0x7d756b);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Rock,
    Bench,
    Craft,
    Altar,
    Flag,
}

/// What someone works at. `r` picks between its looks.
pub fn prop(s: &mut Pen, kind: Prop, b: &Biome, [u, y, v]: P3, r: f32, t: f32) {
    match kind {
        Prop::Rock => {
            let k = 0.72 + r * 0.3;
            s.at(u, y, v, u * 3.0, 1.0);
            s.cone_bent([0.0; 3], k, k * 0.62, k * 0.8, 6, 0x77706a, [0.1, 0.0], |p| p);
            s.cone([0.1, k * 0.8, 0.0], k * 0.62, k * 0.2, k * 0.35, 6, 0x77706a);
            s.cone([k * 0.35, k * 0.4, k * 0.55], k * 0.24, 0.05, k * 0.3, 5, b.ore);
            s.cone([-k * 0.45, k * 0.25, k * 0.5], k * 0.2, 0.05, k * 0.26, 5, b.ore);
        }
        Prop::Bench if r < 0.5 => {
            s.at(u, y, v, r * 3.0, 1.0);
            s.cone([0.0; 3], 0.45, 0.4, 0.5, 7, 0x6a4526).block([0.0, 0.5, 0.0], [0.35, 0.25, 0.35], 0x4b4f57);
            s.block([0.0, 0.75, 0.0], [1.0, 0.25, 0.45], 0x656b75).glow(true).block([0.1, 1.0, 0.0], [0.45, 0.07, 0.16], 0xff9a3c).glow(false);
        }
        Prop::Bench => {
            s.at(u, y, v, r * 2.0, 1.0);
            for i in 0..2 + (r * 5.0) as usize {
                let p = [-0.55 + (i % 3) as f32 * 0.55, (i / 3) as f32 * 0.4, 0.0];
                s.block(p, [0.52, 0.38, 0.5], if i % 2 == 1 { b.wall } else { 0xb9ab90 });
            }
            for x in [-0.95, 0.95] {
                s.cone([x, 0.0, -0.1], 0.06, 0.06, 1.9, 4, 0x8a6238);
            }
            s.block([0.0, 1.3, -0.1], [2.1, 0.08, 0.4], 0xa87a48);
        }
        Prop::Craft => {
            s.at(u, y, v, r * 3.0, 1.0);
            if r < 0.5 {
                s.block([0.0; 3], [1.2, 0.65, 0.7], 0x8a6238).block([-0.25, 0.65, 0.0], [0.3, 0.25, 0.3], b.roof_color);
                s.block([0.3, 0.65, 0.05], [0.35, 0.12, 0.25], 0xe8e0cc);
            } else {
                s.cone([0.0; 3], 0.42, 0.36, 0.45, 7, 0x8a5f35).block([0.1, 0.45, 0.0], [0.9, 0.28, 0.28], 0xb07a45);
                s.block([0.8, 0.0, 0.4], [0.8, 0.26, 0.26], 0xa06e3c);
            }
        }
        Prop::Altar => {
            let f = (t * 2.0).sin() * 0.1;
            s.at(u, y, v, 0.0, 1.0);
            s.cone([0.0; 3], 0.6, 0.5, 0.25, 7, 0x6f6a78).cone([0.0, 0.25, 0.0], 0.22, 0.3, 1.1, 5, 0x857f92).glow(true);
            s.cone([0.0, 1.6 + f, 0.0], 0.05, 0.24, 0.25, 5, b.ore).cone([0.0, 1.85 + f, 0.0], 0.24, 0.0, 0.35, 5, b.ore).glow(false);
        }
        Prop::Flag => {
            let w = (t * 3.0).sin() * 0.08;
            s.at(u, y, v, 0.3, 1.0);
            s.cone([0.0; 3], 0.06, 0.05, 1.9, 4, 0x6b4526);
            s.solid(&[[0.05, 1.3, 0.0], [0.05, 1.9, 0.0], [0.85, 1.6, w], [0.05, 1.6, 0.05]], &[&[0, 1, 2], &[0, 2, 3], &[1, 2, 3]], b.roof_color, |p| p);
        }
    }
}

pub fn fire(s: &mut Pen, [u, y, v]: P3, t: f32) {
    s.at(u, y, v, 0.0, 1.0);
    for i in 0..7 {
        let (b, a) = (i as f32 / 7.0 * std::f32::consts::TAU).sin_cos();
        s.cone([a * 0.75, 0.0, b * 0.75], 0.2, 0.13, 0.2, 5, 0x85857d);
    }
    s.block_bent([0.0, 0.05, 0.0], [1.1, 0.16, 0.18], 0x5b3a1e, |p| rot_y(p, 0.6));
    s.block_bent([0.0, 0.08, 0.0], [1.1, 0.16, 0.18], 0x6a4526, |p| rot_y(p, -0.7));
    let f = (t * 9.0).sin() * 0.12;
    s.glow(true);
    s.cone_bent([0.0, 0.15, 0.0], 0.36, 0.0, 1.15 + f, 6, 0xf2732b, [f * 0.5, 0.0], |p| p);
    s.cone([0.0, 0.2, 0.22], 0.22, 0.0, 0.75 - f, 6, 0xffd75e);
    s.glow(false);
}
