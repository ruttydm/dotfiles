//! Turns sessions into people on the map, and keeps them where they are while the work goes on.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::geom::{Mesh, P2, P3, Pen};
use crate::land::{self, Land, SEA, SEA_COLOR};
use crate::model::{State, Thread, World};
use crate::people::{Kit, Look, Pose, Tool, person};
use crate::rng::{Rng, hash};
use crate::things::{BIOMES, Prop, fire, house, plant, prop};
use crate::geom::{LIT, WATER};

/// People who rest take a bed; a town has this many.
const BEDS: usize = 8;
const SPEED: f32 = 3.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Mine,
    Smith,
    Craft,
    Magic,
    Scout,
    Fish,
    Camp,
    Needs,
    Failed,
    Sleep,
}

impl Act {
    fn of(state: State, act: &str) -> Act {
        match state {
            State::Needs => Act::Needs,
            State::Waiting => Act::Camp,
            State::Watching => Act::Fish,
            State::Failed => Act::Failed,
            State::Resting => Act::Sleep,
            State::Working => match act {
                "mine" => Act::Mine,
                "smith" => Act::Smith,
                "craft" => Act::Craft,
                "scout" => Act::Scout,
                _ => Act::Magic,
            },
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Act::Mine => "running commands",
            Act::Smith => "editing files",
            Act::Craft => "using tools",
            Act::Magic => "thinking",
            Act::Scout => "searching",
            Act::Fish => "waiting on pull requests",
            Act::Camp => "waiting",
            Act::Needs => "needs you",
            Act::Failed => "failed",
            Act::Sleep => "resting",
        }
    }

    fn works(self) -> bool {
        matches!(self, Act::Mine | Act::Smith | Act::Craft | Act::Magic | Act::Scout)
    }

    /// Whether someone can go from one to the other without getting up.
    fn same_place(self, other: Act) -> bool {
        self == other || self.works() && other.works()
    }

    fn prop(self) -> Option<Prop> {
        Some(match self {
            Act::Mine => Prop::Rock,
            Act::Smith => Prop::Bench,
            Act::Craft => Prop::Craft,
            Act::Magic => Prop::Altar,
            Act::Scout => Prop::Flag,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Person {
    /// The session, or the helper's own.
    pub id: String,
    /// The session it belongs to: itself, unless it is a helper.
    pub thread: String,
    pub name: String,
    pub helper: bool,
    pub kit: Kit,
    pub act: Act,
    pub town: String,
    pub at: P2,
    face: f32,
    prop: Option<P2>,
    door: Option<P2>,
    from: P2,
    since: f64,
    r: f32,
}

struct Stance {
    at: P2,
    yaw: f32,
    walking: bool,
}

fn facing(a: P2, b: P2) -> f32 {
    (b[0] - a[0]).atan2(b[1] - a[1])
}

fn dist(a: P2, b: P2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Person {
    fn stance(&self, t: f64) -> Stance {
        let go = |a: P2, b: P2, k: f32| Stance {
            at: [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k],
            yaw: facing(a, b),
            walking: true,
        };
        let here = Stance { at: self.at, yaw: self.face, walking: false };
        let (d, dt) = (dist(self.from, self.at), (t - self.since) as f32);
        let arrive = d / SPEED;
        if d > 0.3 && dt < arrive {
            return go(self.from, self.at, dt / arrive);
        }
        // Now and then a worker walks home and back; a scout is always on the move.
        let Some(door) = self.door.filter(|_| self.act.works()) else { return here };
        let way = (dist(door, self.at) / 1.7).max(0.1);
        let work = if self.act == Act::Scout { 2.5 } else { 14.0 } + self.r * 12.0;
        let c = ((t - self.since) as f32 - arrive + self.r * 9.0).rem_euclid(work + 2.0 * way);
        if c < work || dt < arrive + 1.0 {
            here
        } else if c < work + way {
            go(self.at, door, (c - work) / way)
        } else {
            go(door, self.at, (c - work - way) / way)
        }
    }

    pub fn where_now(&self, t: f64) -> P2 {
        self.stance(t).at
    }

    fn tall(&self) -> f32 {
        match (self.act, self.kit) {
            (Act::Sleep, _) => 1.1,
            (Act::Failed, _) => 1.9,
            (Act::Camp, _) => 2.6,
            (Act::Needs, _) => 5.1,
            (_, Kit::Opus | Kit::Fable) => 3.7,
            _ => 3.1,
        }
    }

    /// Where the name goes.
    pub fn crown(&self) -> P3 {
        [self.at[0], self.tall() * if self.helper { 0.75 } else { 1.0 }, self.at[1]]
    }
}

/// What is kept between launches, so the map stays the same all day and a project's land for good.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    day: String,
    towns: Vec<(String, P2)>,
    biomes: BTreeMap<String, usize>,
}

pub struct Scene {
    pub land: Land,
    pub people: Vec<Person>,
    fires: BTreeMap<String, P2>,
    biomes: BTreeMap<String, usize>,
    /// Goes up whenever the land itself changed.
    pub version: u64,
    keep: Option<PathBuf>,
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

impl Scene {
    /// The map of `day`. With a file, towns stay where that file has them.
    pub fn new(day: &str, keep: Option<PathBuf>) -> Scene {
        let kept: Kept = keep.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut s = Scene { land: Land::new(day), people: vec![], fires: BTreeMap::new(), biomes: kept.biomes, version: 1, keep };
        if kept.day == day {
            for (key, at) in kept.towns {
                let b = s.biome(&key);
                s.land.settle(&key, b, Some(at));
            }
        }
        s
    }

    /// A project's own look: first choice by its name, or the next one nobody has.
    fn biome(&mut self, key: &str) -> usize {
        if let Some(b) = self.biomes.get(key) {
            return *b;
        }
        let first = hash(key) as usize % BIOMES.len();
        let used: BTreeSet<usize> = self.biomes.values().copied().collect();
        let b = (0..BIOMES.len()).map(|i| (first + i) % BIOMES.len()).find(|b| !used.contains(b)).unwrap_or(first);
        self.biomes.insert(key.to_string(), b);
        b
    }

    fn save(&self) {
        let Some(path) = &self.keep else { return };
        let kept = Kept {
            day: self.land.day.clone(),
            towns: self.land.towns.iter().map(|t| (t.key.clone(), t.at)).collect(),
            biomes: self.biomes.clone(),
        };
        if let (Some(dir), Ok(text)) = (path.parent(), serde_json::to_vec(&kept)) {
            std::fs::create_dir_all(dir).ok();
            let tmp = path.with_extension("new");
            if std::fs::write(&tmp, text).is_ok() {
                std::fs::rename(tmp, path).ok();
            }
        }
    }

    /// Brings the map up to date with what the boxes say, at the time `t` on the map's clock.
    pub fn update(&mut self, world: &World, t: f64) {
        let first = self.people.is_empty();
        let mut wanted: Vec<Person> = vec![];
        let mut beds: BTreeMap<String, usize> = BTreeMap::new();
        let mut shown: Vec<(String, &Thread)> = world.threads().filter(|(_, t)| t.shown()).map(|(m, t)| (m.project(t), t)).collect();
        shown.sort_by(|a, b| b.1.since.cmp(&a.1.since));
        for (town, th) in shown {
            if th.state == State::Resting {
                let n = beds.entry(town.clone()).or_default();
                *n += 1;
                if *n > BEDS {
                    continue;
                }
            }
            let new = |id: &str, name: &str, model: &str, helper: bool, act: Act| Person {
                id: id.to_string(), thread: th.id.clone(), name: name.to_string(), helper, kit: Kit::of(model), act, town: town.clone(),
                at: [0.0; 2], face: 0.0, prop: None, door: None, from: [0.0; 2], since: t, r: Rng::new(id).f(),
            };
            wanted.push(new(&th.id, &th.title, &th.model, false, Act::of(th.state, &th.act)));
            for h in &th.helpers {
                let act = if h.needs { Act::Needs } else { Act::of(State::Working, &h.act) };
                wanted.push(new(&h.id, &h.title, &h.model, true, act));
            }
        }
        let work = world.work();
        let mut keys: Vec<(&String, u64)> = work.iter().filter(|w| *w.1 > 0).map(|(k, n)| (k, *n)).collect();
        keys.extend(wanted.iter().filter(|p| !work.get(&p.town).is_some_and(|n| *n > 0)).map(|p| (&p.town, 0)));
        // The busiest project settles first, in the middle.
        keys.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        keys.dedup();
        let (before, mut changed) = (self.land.towns.len(), false);
        for (key, items) in keys {
            let biome = self.biome(key);
            let i = self.land.settle(key, biome, None);
            let here: Vec<&Person> = wanted.iter().filter(|p| &p.town == key).collect();
            let level = land::level(items);
            let houses = if level < 4 { 0.6 } else { 2.2 };
            let crowd: f32 = here.iter().filter(|p| p.act != Act::Fish).map(|p| if p.act == Act::Sleep { 0.6 } else { 1.0 }).sum();
            changed |= self.land.grow(i, crowd + houses);
            let busy = here.iter().any(|p| !matches!(p.act, Act::Sleep | Act::Failed));
            let town = &mut self.land.towns[i];
            changed |= (town.level, town.busy) != (level, busy);
            (town.level, town.busy) = (level, busy);
            for h in 0..if level < 4 { 1 } else if level < 5 && here.len() < 10 { 2 } else { 3 } {
                let owner = format!("house {h}");
                if town_spot(&self.land, i, &owner).is_none() {
                    self.land.take(i, &owner, if h == 0 { 1.7 } else { 1.25 }, if h == 0 { 0.9 } else { 1.0 }, |_, v| -v * 0.42);
                    changed = true;
                }
            }
        }
        if self.land.towns.len() != before {
            changed = true;
            self.save();
        }
        // Whoever left gives their place back before the others look for one.
        let old = std::mem::take(&mut self.people);
        let stay = |p: &Person| wanted.iter().find(|w| w.id == p.id && w.town == p.town && w.act.same_place(p.act));
        for p in old.iter().filter(|p| stay(p).is_none()) {
            if let Some(i) = self.land.town(&p.town) {
                self.land.free(i, &p.id);
            }
        }
        let camps: BTreeSet<&String> = wanted.iter().filter(|p| p.act == Act::Camp).map(|p| &p.town).collect();
        for key in self.fires.keys().filter(|k| !camps.contains(k)).cloned().collect::<Vec<_>>() {
            self.fires.remove(&key);
            if let Some(i) = self.land.town(&key) {
                self.land.free(i, "fire");
            }
        }
        for mut w in wanted {
            let was = old.iter().find(|p| p.id == w.id);
            if let Some(p) = was.filter(|p| p.town == w.town && p.act.same_place(w.act)) {
                let (act, name) = (w.act, w.name);
                w = Person { act, name, ..p.clone() };
            } else {
                let digs = w.act == Act::Fish && self.land.town(&w.town).is_some_and(|i| self.land.towns[i].pond.is_none());
                changed |= digs;
                self.place(&mut w);
                w.from = match was {
                    Some(p) => p.where_now(t),
                    None if first => w.at,
                    None => w.door.unwrap_or(w.at),
                };
            }
            self.people.push(w);
        }
        if changed {
            self.version += 1;
        }
    }

    fn place(&mut self, w: &mut Person) {
        let i = self.land.town(&w.town).expect("every person's town is settled first");
        w.door = self.land.towns[i].spot("house 0").map(|h| [h[0] + 0.3, h[1] + 1.5]);
        match w.act {
            Act::Fish => {
                w.at = self.land.bank(i, &w.id);
                w.face = facing(w.at, self.land.towns[i].pond.unwrap_or(w.at));
            }
            Act::Camp => {
                let f = *self.fires.entry(w.town.clone()).or_insert_with(|| self.land.take(i, "fire", 1.9, 0.93, |_, v| v * 0.1));
                // Seats round the fire, the two sides first.
                let seats = self.people.iter().filter(|p| p.act == Act::Camp && p.town == w.town).map(|p| p.at).collect::<Vec<_>>();
                let seat = (0..8).map(|k| [0.0, std::f32::consts::PI, 0.75, 2.4, 1.57, -0.7, -2.45, -1.57][k]).map(|a: f32| [f[0] + a.cos() * 1.55, f[1] + a.sin() * 1.55])
                    .find(|s| seats.iter().all(|o| dist(*o, *s) > 0.8));
                w.at = seat.unwrap_or([f[0] + w.r * 4.0 - 2.0, f[1] + 2.1]);
                w.face = facing(w.at, f);
            }
            Act::Sleep => {
                w.at = self.land.take(i, &w.id, 0.95, 0.93, |_, v| v * 0.12);
                w.face = 0.4 + w.r * 1.2;
            }
            Act::Needs | Act::Failed => {
                w.at = self.land.take(i, &w.id, 0.9, 0.9, |u, v| v * 0.3 - u.abs() * 0.1);
                w.face = 0.0;
            }
            _ => {
                let near = if w.helper { 0.0 } else { 0.25 };
                let q = self.land.take(i, &w.id, 1.02, 0.93, |u, v| v * 0.08 - u.hypot(v) * near);
                let side = if w.r < 0.5 { -1.0 } else { 1.0 };
                w.at = [q[0] - side * 0.62, q[1] + 0.18];
                w.prop = Some([q[0] + side * 0.62, q[1] - 0.12]);
                w.face = side * 1.35;
            }
        }
    }

    /// The ground and everything that stays still. Returns the lamps in lit windows.
    pub fn build_land(&self, mesh: &mut Mesh) -> Vec<[f32; 4]> {
        let mut lights = vec![];
        mesh.v.clear();
        let far = 500.0;
        let c = |color: u32, kind: u8| {
            let [r, g, b] = crate::geom::rgb(color);
            [r, g, b, kind]
        };
        let y = SEA - 0.03;
        let q = [[-far, y, -far], [far, y, -far], [far, y, far], [-far, y, far]];
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            mesh.tri(t, [0.0, 1.0, 0.0], c(SEA_COLOR, WATER));
        }
        self.land.ground(|t, color, water| mesh.tri(t, [0.0, 1.0, 0.0], c(color, if water { WATER } else { LIT })));
        let mut pen = Pen::new(mesh);
        self.land.plants(|kind, at, size, r| plant(&mut pen, kind, at, size, r));
        for t in &self.land.towns {
            for (h, level) in [(0, t.level), (1, t.level.saturating_sub(2).max(2)), (2, t.level.saturating_sub(2).max(2))] {
                if let Some(at) = t.spot(&format!("house {h}")) {
                    house(&mut pen, t.biome(), [at[0], 0.0, at[1]], &format!("{} {} {h}", t.key, self.land.day), level, t.busy, &mut lights);
                }
            }
        }
        lights
    }

    /// Everything that moves, at time `t`. `marked` stands in a ring of light.
    pub fn build_people(&self, mesh: &mut Mesh, t: f64, marked: Option<&str>, lights: &mut Vec<[f32; 4]>) {
        mesh.v.clear();
        let mut pen = Pen::new(mesh);
        let time = (t % 3600.0) as f32;
        for f in self.fires.values() {
            fire(&mut pen, [f[0], 0.0, f[1]], time);
            lights.push([f[0], 0.9, f[1], 5.5 + (time * 8.0).sin() * 0.25]);
        }
        for p in &self.people {
            let Some(town) = self.land.town(&p.town).map(|i| &self.land.towns[i]) else { continue };
            if let (Some(kind), Some(at)) = (p.act.prop(), p.prop) {
                prop(&mut pen, kind, town.biome(), [at[0], 0.0, at[1]], p.r, time);
                if kind == Prop::Altar {
                    lights.push([at[0], 1.8, at[1], 2.4]);
                }
            }
            let s = p.stance(t);
            let floor = self.land.floor(s.at);
            if marked == Some(p.id.as_str()) {
                pen.at(s.at[0], floor + 0.03, s.at[1], time, 1.0).glow(true);
                pen.cone([0.0; 3], 0.95, 0.95, 0.03, 12, 0xffd75e).glow(false);
            }
            let (pose, tool) = match p.act {
                _ if s.walking && !matches!(p.act, Act::Sleep | Act::Failed) => (Pose::Walk, Tool::None),
                Act::Mine => (Pose::Mine, Tool::Pick),
                Act::Smith | Act::Craft => (Pose::Smith, Tool::Hammer),
                Act::Magic => (Pose::Cast, Tool::Staff),
                Act::Scout => (Pose::Stand, Tool::None),
                Act::Fish => (Pose::Fish, Tool::Rod),
                Act::Camp => (Pose::Sit, Tool::None),
                Act::Needs => (Pose::Wave, Tool::None),
                Act::Failed if s.walking => (Pose::Walk, Tool::None),
                Act::Failed => (Pose::Grave, Tool::None),
                Act::Sleep if s.walking => (Pose::Walk, Tool::None),
                Act::Sleep => (Pose::Lie, Tool::None),
            };
            let size = if pose == Pose::Lie { 0.95 } else if p.helper { 0.98 } else { 1.3 };
            person(&mut pen, [s.at[0], floor, s.at[1]], &Look { kit: p.kit, pose, tool, yaw: s.yaw, phase: p.r * 10.0, size }, time);
            if p.act != Act::Sleep {
                lights.push([s.at[0], 1.2, s.at[1], if p.act == Act::Needs { 2.6 } else { 1.7 }]);
            }
        }
    }
}

fn town_spot(land: &Land, town: usize, owner: &str) -> Option<P2> {
    land.towns[town].spot(owner)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::demo;

    fn of<'a>(s: &'a Scene, id: &str) -> &'a Person {
        s.people.iter().find(|p| p.id == id).unwrap()
    }

    #[test]
    fn people_keep_their_place_and_walk_when_their_work_changes() {
        let mut w = demo::world();
        let mut s = Scene::new("2026-01-05", None);
        s.update(&w, 0.0);
        let id = w.boxes[0].threads.iter().find(|t| t.state == State::Working).unwrap().id.clone();
        let (at, others) = (of(&s, &id).at, s.people.len());
        let set = |w: &mut World, f: &dyn Fn(&mut Thread)| f(w.boxes[0].threads.iter_mut().find(|t| t.id == id).unwrap());
        set(&mut w, &|t| t.act = "smith".into());
        s.update(&w, 10.0);
        assert_eq!((of(&s, &id).at, of(&s, &id).act, s.people.len()), (at, Act::Smith, others));
        set(&mut w, &|t| t.state = State::Needs);
        s.update(&w, 20.0);
        let p = of(&s, &id);
        assert_eq!(p.act, Act::Needs);
        assert_ne!(p.at, at);
        assert!(dist(p.where_now(20.0), p.at) > 0.5, "it starts from where it was");
        assert!(dist(p.where_now(40.0), p.at) < 0.01, "and arrives");
    }

    #[test]
    fn a_map_is_kept_for_the_day_and_new_the_next() {
        let dir = std::env::temp_dir().join(format!("gingerscape-test-{}", std::process::id()));
        let file = dir.join("map.json");
        let towns = |day: &str| {
            let mut s = Scene::new(day, Some(file.clone()));
            s.update(&demo::world(), 0.0);
            s.land.towns.iter().map(|t| (t.key.clone(), t.at, t.biome)).collect::<Vec<_>>()
        };
        let (a, b, c) = (towns("2026-01-05"), towns("2026-01-05"), towns("2026-01-06"));
        std::fs::remove_dir_all(dir).ok();
        assert_eq!(a, b);
        assert!(a.iter().all(|t| !c.iter().any(|o| o.1 == t.1)));
        for t in &a {
            assert_eq!(c.iter().find(|o| o.0 == t.0).unwrap().2, t.2, "a project keeps its look");
        }
        let looks: BTreeSet<usize> = a.iter().map(|t| t.2).collect();
        assert_eq!(looks.len(), a.len(), "no two projects look alike");
    }

    #[test]
    fn only_what_changed_rebuilds_the_land() {
        let mut w = demo::world();
        let mut s = Scene::new("2026-01-05", None);
        s.update(&w, 0.0);
        let v = s.version;
        s.update(&w, 1.0);
        assert_eq!(s.version, v);
        w.boxes[0].projects.get_mut("p6").unwrap().items += 100;
        s.update(&w, 2.0);
        assert!(s.version > v);
    }
}
