//! The map of a day. It starts from the date, so every day looks different, and it grows while you
//! work: each project that wakes up settles a new piece of land next to what is already there.

use crate::geom::{P2, scale_color};
use crate::rng::{Rng, cell, hills, noise};
use crate::things::{BIOMES, Biome, Plant};

/// The smallest gap between two towns' centres, and so how wide a town can get.
const GAP: f32 = 11.6;
pub const MAX_R: f32 = 5.4;
const POND_R: f32 = 2.5;
pub const SEA: f32 = -0.5;
pub const SEA_COLOR: u32 = 0x3c78b4;

struct Wild {
    name: &'static str,
    ground: [u32; 2],
    plants: [Plant; 3],
}

const WILD: [Wild; 7] = [
    Wild { name: "Green", ground: [0x5f9a3c, 0x68a542], plants: [Plant::Oak, Plant::Oak, Plant::Pine] },
    Wild { name: "Amber", ground: [0x9a9440, 0xa88a3c], plants: [Plant::Amber, Plant::Oak, Plant::Amber] },
    Wild { name: "Frozen", ground: [0xd5dee2, 0xc3d0d6], plants: [Plant::SnowPine, Plant::SnowPine, Plant::Stone] },
    Wild { name: "Golden", ground: [0xb9ab55, 0xaea04c], plants: [Plant::Oak, Plant::Stone, Plant::Hay] },
    Wild { name: "Misty", ground: [0x55806a, 0x4d7763], plants: [Plant::Pine, Plant::Cypress, Plant::Fern] },
    Wild { name: "Blooming", ground: [0x84b25c, 0x92bd68], plants: [Plant::Blossom, Plant::Birch, Plant::Blossom] },
    Wild { name: "Birch", ground: [0x9fb34a, 0x93a842], plants: [Plant::Birch, Plant::Birch, Plant::Stone] },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Lakes,
    Valley,
    Shore,
    Isles,
}

/// A place in a town that someone or something has taken.
#[derive(Clone, Debug)]
pub struct Spot {
    pub owner: String,
    pub at: P2,
    pub rad: f32,
}

#[derive(Clone, Debug)]
pub struct Town {
    pub key: String,
    pub at: P2,
    pub r: f32,
    /// The pond where people wait for pull requests, once someone does.
    pub pond: Option<P2>,
    pub biome: usize,
    /// 1 is a tent, 5 a town with a tower.
    pub level: u8,
    /// Somebody is home, so the windows are lit.
    pub busy: bool,
    pub spots: Vec<Spot>,
}

impl Town {
    pub fn biome(&self) -> &'static Biome {
        &BIOMES[self.biome % BIOMES.len()]
    }

    pub fn spot(&self, owner: &str) -> Option<P2> {
        self.spots.iter().find(|s| s.owner == owner).map(|s| s.at)
    }
}

struct Road {
    #[cfg(test)]
    ends: [usize; 2],
    bends: [P2; 3],
}

pub struct Land {
    pub day: String,
    salt: u32,
    wild: &'static Wild,
    shape: Shape,
    hill: f32,
    river: [f32; 4],
    river_across: bool,
    shore: f32,
    lakes: Vec<[f32; 3]>,
    pub towns: Vec<Town>,
    roads: Vec<Road>,
}

fn dist(a: P2, b: P2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn to_segment(p: P2, a: P2, b: P2) -> f32 {
    let (c, d) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * c + (p[1] - a[1]) * d) / (c * c + d * d).max(1e-6)).clamp(0.0, 1.0);
    dist(p, [a[0] + t * c, a[1] + t * d])
}

pub fn level(items: u64) -> u8 {
    match items {
        0..30 => 1,
        30..120 => 2,
        120..450 => 3,
        450..1500 => 4,
        _ => 5,
    }
}

impl Land {
    pub fn new(day: &str) -> Land {
        let mut r = Rng::new(&format!("land {day}"));
        let wild = r.pick(&WILD);
        let shape = *r.pick(&[Shape::Lakes, Shape::Valley, Shape::Shore, Shape::Isles]);
        let salt = (r.f() * 90_000.0) as u32;
        Land {
            day: day.to_string(),
            salt,
            wild,
            shape,
            hill: r.range(0.6, 2.1),
            river: [r.range(0.0, 6.0), r.range(2.0, 5.5), r.range(0.16, 0.3), r.range(-4.0, 4.0)],
            river_across: r.f() < 0.5,
            shore: r.range(0.0, std::f32::consts::TAU),
            lakes: (0..5).map(|_| [r.range(-18.0, 18.0), r.range(-16.0, 16.0), r.range(2.5, 6.0)]).collect(),
            towns: Vec::new(),
            roads: Vec::new(),
        }
    }

    pub fn name(&self) -> String {
        format!("The {} {:?}", self.wild.name, self.shape)
    }

    pub fn snows(&self) -> bool {
        self.wild.name == "Frozen"
    }

    pub fn town(&self, key: &str) -> Option<usize> {
        self.towns.iter().position(|t| t.key == key)
    }

    /// Gives a project its piece of land and returns its number. `at` is where it was before, if it
    /// was on this map already.
    pub fn settle(&mut self, key: &str, biome: usize, at: Option<P2>) -> usize {
        if let Some(i) = self.town(key) {
            return i;
        }
        let at = at.unwrap_or_else(|| self.site(key));
        let i = self.towns.len();
        if let Some(near) = (0..i).min_by(|a, b| dist(self.towns[*a].at, at).total_cmp(&dist(self.towns[*b].at, at))) {
            let a = self.towns[near].at;
            let k = Rng::new(&format!("road {} {key}", self.day)).range(-0.22, 0.22);
            let mid = [(a[0] + at[0]) / 2.0 + (at[1] - a[1]) * k, (a[1] + at[1]) / 2.0 - (at[0] - a[0]) * k];
            self.roads.push(Road {
                #[cfg(test)]
                ends: [near, i],
                bends: [a, mid, at],
            });
        }
        self.towns.push(Town {
            key: key.to_string(), at, r: 3.4, pond: None, biome, level: 1, busy: false, spots: Vec::new(),
        });
        i
    }

    /// The roomiest free site near the middle of what is there.
    fn site(&self, key: &str) -> P2 {
        let mut r = Rng::new(&format!("site {} {key}", self.day));
        let n = self.towns.len() as f32;
        if self.towns.is_empty() {
            return [r.range(-3.0, 3.0), r.range(-3.0, 3.0)];
        }
        let mid = self.towns.iter().fold([0.0, 0.0], |m, t| [m[0] + t.at[0] / n, m[1] + t.at[1] / n]);
        let mut reach = GAP;
        loop {
            let mut best: Option<(f32, P2)> = None;
            for _ in 0..160 {
                let (s, c) = r.range(0.0, std::f32::consts::TAU).sin_cos();
                let q = r.f().sqrt() * reach;
                let p = [mid[0] + c * q * 1.15, mid[1] + s * q];
                let near = self.towns.iter().map(|t| dist(t.at, p)).fold(f32::MAX, f32::min);
                if near < GAP {
                    continue;
                }
                let score = dist(p, mid) + (near - GAP) * 0.5 + r.f() * 4.0;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, p));
                }
            }
            if let Some((_, p)) = best {
                return p;
            }
            reach += 3.0;
        }
    }

    /// Makes room for `people` in a town; it never shrinks during the day.
    pub fn grow(&mut self, town: usize, people: f32) -> bool {
        let t = &mut self.towns[town];
        let r = (2.45 + people.sqrt() * 1.08).clamp(3.4, MAX_R);
        let more = r > t.r + 0.01;
        if more {
            t.r = r;
        }
        more
    }

    /// Digs the town's pond on the side with the most room.
    pub fn dig(&mut self, town: usize) -> P2 {
        let t = &self.towns[town];
        if let Some(p) = t.pond {
            return p;
        }
        let mut best = (f32::MIN, t.at);
        for i in 0..16 {
            let (s, c) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            let p = [t.at[0] + c * (t.r + 1.7), t.at[1] + s * (t.r + 1.5)];
            let others = self.towns.iter().enumerate().filter(|(j, _)| *j != town).map(|(_, o)| dist(o.at, p) - o.r);
            let roads = self.roads.iter().map(|r| to_segment(p, r.bends[0], r.bends[1]).min(to_segment(p, r.bends[1], r.bends[2])) * 0.8);
            let taken = t.spots.iter().map(|s| dist(s.at, p) - s.rad);
            let score = others.chain(roads).chain(taken).fold(5.0, f32::min) + s * 0.5;
            if score > best.0 {
                best = (score, p);
            }
        }
        let t = &mut self.towns[town];
        t.spots.push(Spot { owner: "pond".into(), at: best.1, rad: POND_R * 0.95 });
        *t.pond.insert(best.1)
    }

    /// Finds `owner` a free place in a town, the best by `likes` (given the offset from the middle).
    pub fn take(&mut self, town: usize, owner: &str, rad: f32, edge: f32, likes: impl Fn(f32, f32) -> f32) -> P2 {
        let mut r = Rng::new(&format!("spot {} {} {owner}", self.day, self.towns[town].key));
        let t = &mut self.towns[town];
        let mut best = (f32::MIN, t.at);
        for _ in 0..110 {
            let (s, c) = r.range(0.0, std::f32::consts::TAU).sin_cos();
            let q = r.f().sqrt() * (t.r * edge - rad * 0.5);
            let p = [t.at[0] + c * q, t.at[1] + s * q];
            let free = t.spots.iter().map(|o| (o.at[0] - p[0]).hypot((o.at[1] - p[1]) * 0.95) - rad - o.rad).fold(9.0, f32::min);
            let score = if free < 0.0 { free * 6.0 } else { free.min(0.5) } + likes(c * q, s * q) + r.f() * 0.3;
            if score > best.0 {
                best = (score, p);
            }
        }
        t.spots.push(Spot { owner: owner.to_string(), at: best.1, rad });
        best.1
    }

    /// A place at the water's edge for the `i`th person fishing.
    pub fn bank(&mut self, town: usize, owner: &str) -> P2 {
        let pond = self.dig(town);
        let t = &self.towns[town];
        let base = (t.at[1] - pond[1]).atan2(t.at[0] - pond[0]);
        let mut best = (f32::MIN, t.at);
        for i in 0..11 {
            let turn = (i + 1) / 2 * if i % 2 == 0 { 1 } else { -1 };
            let (s, c) = (base + turn as f32 * 0.5).sin_cos();
            let on = |q: f32| [pond[0] + c * q, pond[1] + s * q];
            let mut q = POND_R + 1.6;
            while q > 0.8 && !self.water(on(q)) {
                q -= 0.1;
            }
            let p = on(q + 0.5);
            if self.water(p) {
                continue;
            }
            let free = t.spots.iter().filter(|o| o.owner != "pond").map(|o| dist(o.at, p) - o.rad - 0.75).fold(0.5, f32::min);
            let score = free * 4.0 - i as f32 * 0.12;
            if score > best.0 {
                best = (score, p);
            }
        }
        self.towns[town].spots.push(Spot { owner: owner.to_string(), at: best.1, rad: 0.75 });
        best.1
    }

    pub fn free(&mut self, town: usize, owner: &str) {
        self.towns[town].spots.retain(|s| s.owner != owner);
    }

    fn jitter(&self, p: P2) -> f32 {
        (hills(p[0] * 0.25, p[1] * 0.25, self.salt) - 0.5) * 5.0
    }

    fn road(&self, p: P2) -> f32 {
        let d = self.roads.iter().map(|r| to_segment(p, r.bends[0], r.bends[1]).min(to_segment(p, r.bends[1], r.bends[2]))).fold(9.0, f32::min);
        d + (noise(p[0] * 0.9, p[1] * 0.9, self.salt + 3) - 0.5) * 0.5
    }

    /// The nearest town, and how far off as a part of its radius.
    fn near(&self, p: P2) -> Option<(&Town, f32)> {
        self.towns.iter().map(|t| (t, dist(p, t.at) / t.r)).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far past the edge of any town.
    fn off(&self, p: P2) -> f32 {
        self.towns.iter().map(|t| dist(p, t.at) - t.r).fold(60.0, f32::min)
    }

    /// How much wild land there is around the towns before the sea.
    fn margin(&self) -> f32 {
        if self.shape == Shape::Isles { 1.9 } else { 6.5 }
    }

    pub fn water(&self, p: P2) -> bool {
        let j = self.jitter(p);
        let near = self.near(p).map_or(9.0, |n| n.1);
        if near > 0.84 && self.towns.iter().filter_map(|t| t.pond).any(|b| dist(p, b) + j * 0.16 < POND_R) {
            return true;
        }
        if near < 1.06 + j * 0.04 {
            return false;
        }
        if self.off(p) + j * 0.55 * if self.shape == Shape::Isles { 1.0 } else { 1.6 } > self.margin() {
            return true;
        }
        let [u, v] = p;
        match self.shape {
            Shape::Lakes => self.lakes.iter().any(|b| dist(p, [b[0], b[1]]) + j * 0.6 < b[2]),
            Shape::Valley => {
                let [phase, swing, wave, aside] = self.river;
                let d = if self.river_across {
                    (v - aside - (u * wave + phase).sin() * swing).abs()
                } else {
                    (u - aside - (v * wave + phase).sin() * swing).abs()
                };
                d + j * 0.25 < 1.9
            }
            Shape::Shore => {
                let (s, c) = self.shore.sin_cos();
                u * c + v * s > 7.5 + j
            }
            Shape::Isles => false,
        }
    }

    pub fn height(&self, p: P2) -> f32 {
        let road = self.road(p);
        if self.water(p) {
            return if road < 0.75 { 0.08 } else { SEA };
        }
        let near = self.near(p).map_or(9.0, |n| n.1);
        let rise = ((near - 1.05) * 1.3).min((road - 0.9) * 0.6).clamp(0.0, 1.0);
        // Hills run down to the shore instead of ending in a cliff.
        let mut dry = 0;
        if rise > 0.0 {
            for i in 0..12 {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                let q = if i < 6 { 1.4 } else { 3.0 };
                dry += i32::from(!self.water([p[0] + c * q, p[1] + s * q]));
            }
        }
        let rise = rise * (dry as f32 / 12.0).powi(3);
        let hill = (hills(p[0] * 0.17, p[1] * 0.17, self.salt + 20) - 0.38) * 4.2 * self.hill;
        (hill * rise).max(-0.02) + (cell((p[0] * 50.0) as i32, (p[1] * 50.0) as i32, self.salt) - 0.5) * 0.05
    }

    /// Where someone stands: on the ground, or on a bridge.
    pub fn floor(&self, p: P2) -> f32 {
        self.height(p).max(0.0)
    }

    /// The ground's colour, and whether it is water.
    fn color(&self, p: P2) -> (u32, bool) {
        let ([u, v], road, snow) = (p, self.road(p), self.snows());
        if self.water(p) {
            if road < 0.72 {
                return (if ((u + v) * 2.0).floor() as i32 % 2 == 0 { 0x99693a } else { 0xa87a48 }, false);
            }
            let open = [[u + 0.9, v], [u - 0.9, v], [u, v + 0.9], [u, v - 0.9]].into_iter().all(|q| self.water(q));
            return (if open { SEA_COLOR } else if snow { 0xa9cfe2 } else { 0x5a9dcb }, true);
        }
        let (town, d) = match self.near(p) {
            Some((t, d)) => (Some(t), d),
            None => (None, 9.0),
        };
        if road < 0.68 && d >= 0.5 {
            return (if snow { 0xa59880 } else { 0xb3935c }, false);
        }
        let q = usize::from(noise(u * 0.5, v * 0.5, self.salt + 9) <= 0.5);
        let d = d + self.jitter(p) * 0.09;
        if let Some(t) = town.filter(|_| d < 1.55) {
            let c = t.biome().ground[q];
            let trod = d < 0.8 && cell((u * 1.3).round() as i32, (v * 1.3).round() as i32, self.salt) > 0.62;
            return (if trod { scale_color(c, 0.87) } else { c }, false);
        }
        if [[u + 1.0, v], [u - 1.0, v], [u, v + 1.0], [u, v - 1.0]].into_iter().any(|q| self.water(q)) {
            return (if snow { 0xcfc8b4 } else { 0xd8c58a }, false);
        }
        (self.wild.ground[q], false)
    }

    /// The box the towns fit in: left, top, right, bottom.
    pub fn bounds(&self) -> [f32; 4] {
        self.towns.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, t| {
            [b[0].min(t.at[0] - t.r), b[1].min(t.at[1] - t.r), b[2].max(t.at[0] + t.r), b[3].max(t.at[1] + t.r)]
        })
    }

    /// Calls `each` with every triangle of ground: its corners, its colour and whether it is water.
    pub fn ground(&self, mut each: impl FnMut([[f32; 3]; 3], u32, bool)) {
        if self.towns.is_empty() {
            return;
        }
        const STEP: f32 = 0.85;
        let (b, m) = (self.bounds(), self.margin() + 6.0);
        let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        let n = (((b[2] - b[0]).hypot(b[3] - b[1]) / 2.0 + m) / STEP).ceil() as i32;
        // The grid is turned, so its lines don't run along the screen, and is fixed to the world, so
        // it stays put when the land grows.
        let (s, c) = 0.5f32.sin_cos();
        let (gi, gj) = (((mid[0] * c - mid[1] * s) / STEP).round() as i32, ((mid[0] * s + mid[1] * c) / STEP).round() as i32);
        let point = |i: i32, j: i32| {
            let (x, z) = (
                (i as f32 + (cell(i, j, 1) - 0.5) * 0.3) * STEP,
                (j as f32 + (cell(j, i, 2) - 0.5) * 0.3) * STEP,
            );
            let p = [x * c + z * s, -x * s + z * c];
            (self.off(p) < m).then(|| [p[0], self.height(p), p[1]])
        };
        let side = (2 * n + 1) as usize;
        let all: Vec<_> = (0..side * side).map(|k| point(gi - n + (k / side) as i32, gj - n + (k % side) as i32)).collect();
        for i in 0..side - 1 {
            for j in 0..side - 1 {
                let corners = [all[i * side + j], all[(i + 1) * side + j], all[(i + 1) * side + j + 1], all[i * side + j + 1]];
                let [Some(a), Some(b), Some(c), Some(d)] = corners else { continue };
                for t in [[a, b, c], [a, c, d]] {
                    let mid = [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0];
                    let (color, water) = self.color(mid);
                    let k = 0.965 + cell((mid[0] * 31.0) as i32, (mid[1] * 31.0) as i32, 5) * 0.07;
                    each(t, if water { color } else { scale_color(color, k) }, water);
                }
            }
        }
    }

    /// Calls `each` with every wild plant: what, where, how big and a number of its own.
    pub fn plants(&self, mut each: impl FnMut(Plant, [f32; 3], f32, f32)) {
        if self.towns.is_empty() {
            return;
        }
        const STEP: f32 = 1.9;
        let (b, m) = (self.bounds(), self.margin() + 4.0);
        let grid = |x: f32| (x / STEP).floor() as i32;
        for i in grid(b[0] - m)..=grid(b[2] + m) {
            for j in grid(b[1] - m)..=grid(b[3] + m) {
                let r = |k: u32| cell(i, j, self.salt + 40 + k);
                let p = [(i as f32 + r(0)) * STEP, (j as f32 + r(1)) * STEP];
                let [u, v] = p;
                if noise(u * 0.3, v * 0.3, self.salt + 5) < 0.36 + r(2) * 0.2 || self.road(p) < 1.0 {
                    continue;
                }
                let Some((t, d)) = self.near(p) else { continue };
                // Nothing tall right in front of a town.
                let hides = v > t.at[1] && dist([u, v - 1.6], t.at) < t.r * 1.02;
                if d < 1.08 || hides || self.water(p) || self.water([u, v + 0.8]) {
                    continue;
                }
                let of: &[Plant] = if d < 1.75 { t.biome().plants } else { &self.wild.plants };
                let kind = of[((r(3) * of.len() as f32) as usize).min(of.len() - 1)];
                each(kind, [u, self.height(p), v], 0.55 + r(4) * 0.5, r(5));
            }
        }
    }

    /// The towns a road joins, for tests.
    #[cfg(test)]
    fn joined(&self) -> usize {
        let mut seen = vec![false; self.towns.len()];
        seen[0] = true;
        for r in &self.roads {
            assert!(seen[r.ends[0]], "a road starts at a town that is already joined");
            seen[r.ends[1]] = true;
        }
        seen.iter().filter(|s| **s).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land(day: usize, towns: usize) -> Land {
        let mut l = Land::new(&format!("day {day}"));
        for i in 0..towns {
            l.settle(&format!("project {i}"), i, None);
        }
        l
    }

    #[test]
    fn towns_never_overlap_and_all_have_a_road() {
        for day in 0..120 {
            let l = land(day, 3 + day % 14);
            for (i, a) in l.towns.iter().enumerate() {
                for b in &l.towns[i + 1..] {
                    assert!(dist(a.at, b.at) > 2.0 * MAX_R, "{} day {day}", l.name());
                }
                assert!(!l.water(a.at));
            }
            assert_eq!(l.joined(), l.towns.len());
        }
    }

    #[test]
    fn nobody_stands_in_water_or_on_each_other() {
        let (mut wet, mut close, mut people) = (0, 0, 0);
        for day in 0..60 {
            let mut l = land(day, 8);
            for t in 0..8 {
                let n = 1 + (day + t) % 9;
                l.grow(t, n as f32);
                l.take(t, "house", 1.7, 0.9, |_, v| -v * 0.42);
                let mut all = vec![];
                for i in 0..1 + t % 3 {
                    all.push(l.bank(t, &format!("fisher {i}")));
                }
                for i in 0..n {
                    all.push(l.take(t, &format!("worker {i}"), 1.02, 0.93, |_, _| 0.0));
                }
                people += all.len();
                wet += all.iter().filter(|p| l.water(**p)).count();
                for (i, a) in all.iter().enumerate() {
                    close += all[i + 1..].iter().filter(|b| dist(*a, **b) < 0.9).count();
                }
            }
        }
        assert_eq!(wet, 0, "of {people}");
        assert!(close * 60 < people, "{close} pairs too close, of {people}");
    }

    #[test]
    fn a_new_project_leaves_the_others_where_they_were() {
        let (a, b) = (land(3, 5), land(3, 9));
        for (x, y) in a.towns.iter().zip(&b.towns) {
            assert_eq!(x.at, y.at);
        }
        assert_ne!(land(4, 5).towns[1].at, a.towns[1].at);
    }

    #[test]
    fn work_builds_up_a_town() {
        assert_eq!([0, 29, 30, 119, 120, 450, 1500].map(level), [1, 1, 2, 2, 3, 4, 5]);
    }
}
