//! The window's state, and what keys and the pointer do to it.

use std::process::{Command, Stdio};

use chrono::{DateTime, Timelike, Utc};
use rune::{Key, KeyEvent, Tx};

use crate::camera::Camera;
use crate::geom::P2;
use crate::model::{Machine, State, Thread, World};
use crate::scene::{Person, Scene};

pub struct App {
    pub world: World,
    /// Something keeps the picture up to date.
    pub live: bool,
    pub scene: Scene,
    pub camera: Camera,
    pub hover: Option<String>,
    pub picked: Option<String>,
    pub list: bool,
    /// The hour to show instead of the real one, in pictures.
    pub fixed_hour: Option<f32>,
    /// The moment "for 5 minutes" counts to, in pictures.
    pub fixed_now: Option<DateTime<Utc>>,
    pub clock: f64,
    minute: i64,
}

impl App {
    pub fn new(scene: Scene) -> App {
        App {
            world: World::default(), live: false, scene, camera: Camera::new(), hover: None, picked: None, list: true, fixed_hour: None,
            fixed_now: None, clock: 0.0, minute: 0,
        }
    }

    pub fn show(&mut self, world: World, live: bool) {
        let size = self.scene.land.towns.len();
        self.world = world;
        self.live = live;
        self.scene.update(&self.world, self.clock);
        if let Some(p) = &self.picked
            && !self.scene.people.iter().any(|q| &q.id == p)
        {
            self.picked = None;
        }
        self.resize(self.camera.size);
        if size == 0 || self.camera.follow {
            self.fit();
        }
        if size == 0 {
            self.camera.now = self.camera.to;
        }
    }

    /// Starts a new map, as every morning.
    pub fn new_day(&mut self, scene: Scene) {
        self.scene = scene;
        self.camera = Camera { size: self.camera.size, cover: self.camera.cover, ..Camera::new() };
        let world = std::mem::take(&mut self.world);
        self.show(world, self.live);
    }

    pub fn fit(&mut self) {
        self.camera.follow = true;
        self.camera.fit(self.scene.land.bounds());
    }

    pub fn resize(&mut self, size: P2) {
        let cover = if self.listing() { crate::ui::LIST_W } else { 0.0 };
        if self.camera.size != size || self.camera.cover != cover {
            (self.camera.size, self.camera.cover) = (size, cover);
            if self.camera.follow {
                let first = self.clock < 0.5;
                self.fit();
                if first {
                    self.camera.now = self.camera.to;
                }
            }
        }
    }

    /// The list is open and has someone on it.
    pub fn listing(&self) -> bool {
        self.list && self.world.threads().any(|(_, t)| t.shown())
    }

    pub fn hour(&self) -> f32 {
        self.fixed_hour.unwrap_or_else(|| {
            let now = chrono::Local::now();
            now.hour() as f32 + now.minute() as f32 / 60.0
        })
    }

    pub fn marked(&self) -> Option<&str> {
        self.hover.as_deref().or(self.picked.as_deref())
    }

    /// A session and the box it is on.
    pub fn thread(&self, id: &str) -> Option<(&Machine, &Thread)> {
        self.world.threads().find(|(_, t)| t.id == id)
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.scene.people.iter().find(|p| p.id == id)
    }

    /// Who is at this point in the window.
    pub fn at(&self, p: P2) -> Option<String> {
        let reach = (self.camera.now.zoom * 1.1).clamp(14.0, 40.0);
        let far = |q: &Person| {
            let [u, v] = q.where_now(self.clock);
            let [x, y] = self.camera.project([u, if q.helper { 0.9 } else { 1.2 }, v]);
            (x - p[0]).hypot((y - p[1]) * 0.8)
        };
        self.scene.people.iter().map(|q| (far(q), q)).filter(|(d, _)| *d < reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, q)| q.id.clone())
    }

    /// Selects someone and brings them into view if they are out of it.
    pub fn pick(&mut self, id: &str, fly: bool) {
        self.picked = Some(id.to_string());
        if let Some(at) = self.person(id).filter(|_| fly).map(|p| p.at) {
            self.camera.to.at = at;
            self.camera.to.zoom = self.camera.to.zoom.max(26.0);
            self.camera.follow = false;
        }
    }

    /// Opens a session in T3.
    pub fn open(&self, id: &str) {
        if let Some((m, t)) = self.thread(id) {
            launch(&m.link(t));
        }
    }

    /// The next session in the list, those that need you first.
    fn step(&mut self, by: isize) {
        let all: Vec<String> = self.listed().map(|(_, t)| t.id.clone()).collect();
        if all.is_empty() {
            return;
        }
        let now = self.picked.as_ref().and_then(|p| all.iter().position(|a| a == p));
        let next = now.map_or(if by < 0 { all.len() - 1 } else { 0 }, |i| (i as isize + by).rem_euclid(all.len() as isize) as usize);
        self.pick(&all[next].clone(), true);
    }

    /// The sessions in the list, in its order.
    pub fn listed(&self) -> impl Iterator<Item = (&Machine, &Thread)> {
        let mut all: Vec<_> = self.world.threads().filter(|(_, t)| t.shown()).collect();
        all.sort_by(|a, b| a.1.state.cmp(&b.1.state).then(b.1.unread.cmp(&a.1.unread)).then(b.1.since.cmp(&a.1.since)));
        all.into_iter()
    }

    /// How long a session has been as it is, for those that wait or rest.
    pub fn age(&self, t: &Thread) -> Option<String> {
        if t.state == State::Working {
            return None;
        }
        let since = DateTime::parse_from_rfc3339(&t.since).ok()?;
        let minutes = (self.fixed_now.unwrap_or_else(Utc::now) - since.to_utc()).num_minutes();
        Some(match minutes {
            ..1 => "just now".to_string(),
            1..60 => format!("{minutes} min"),
            60..1440 => format!("{} h", minutes / 60),
            _ => format!("{} d", minutes / 1440),
        })
    }

    pub fn poll(&mut self, t: f64, _: &mut Tx) -> bool {
        let dt = (t - self.clock).clamp(0.0, 0.1) as f32;
        self.clock = t;
        let moved = self.camera.glide(dt);
        // Once a minute the ages in the list change.
        let minute = (t / 60.0) as i64;
        let tick = std::mem::replace(&mut self.minute, minute) != minute;
        moved || tick
    }

    pub fn key(&mut self, e: &KeyEvent, _: &mut Tx) -> bool {
        let mid = [(self.camera.size[0] - self.camera.cover) / 2.0, self.camera.size[1] / 2.0];
        match &e.key {
            Key::Left => self.camera.to.turn += 0.4,
            Key::Right => self.camera.to.turn -= 0.4,
            Key::Up => self.camera.zoom(1.25, mid, false),
            Key::Down => self.camera.zoom(0.8, mid, false),
            Key::Escape => self.picked = None,
            Key::Enter => {
                if let Some(t) = self.picked.as_ref().and_then(|p| self.person(p)).map(|p| p.thread.clone()) {
                    self.open(&t);
                }
            }
            Key::Text(c) => match c.as_str() {
                "+" | "=" => self.camera.zoom(1.25, mid, false),
                "-" => self.camera.zoom(0.8, mid, false),
                "0" | "f" => {
                    self.camera.to.turn = 0.0;
                    self.fit();
                }
                "l" => {
                    self.list = !self.list;
                    self.resize(self.camera.size);
                }
                "j" | "n" => self.step(1),
                "k" | "p" => self.step(-1),
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// Opens a link with the desktop's own handler. Rune only opens web pages.
pub fn launch(url: &str) {
    // Links come from the boxes, so never let one open a file or another app.
    if rune::is_headless() || !["https://", "http://", "t3code://threads/"].iter().any(|s| url.starts_with(s)) {
        return;
    }
    if let Ok(mut child) = Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// A model's name as people say it: `claude-opus-5-6` is Opus 5.6.
pub fn model_name(id: &str) -> String {
    let id = id.rsplit('/').next().unwrap_or(id).split('[').next().unwrap_or("");
    let mut out = String::new();
    for w in id.trim_start_matches("claude-").split('-').filter(|w| !w.is_empty()) {
        let number = w.starts_with(|c: char| c.is_ascii_digit());
        if number && out.ends_with(|c: char| c.is_ascii_digit()) {
            out.push('.');
        } else if !out.is_empty() {
            out.push(' ');
        }
        if matches!(w, "gpt" | "glm") {
            out.push_str(&w.to_uppercase());
        } else {
            let mut c = w.chars();
            out.extend(c.next().into_iter().flat_map(char::to_uppercase));
            out.push_str(c.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn models_have_readable_names() {
        let names = ["claude-opus-5-6", "gemini-4-neon-high", "gpt-6.3-astra", "zai/glm-5.4", "claude-opus-5-6[1m]", ""].map(model_name);
        assert_eq!(names, ["Opus 5.6", "Gemini 4 Neon High", "GPT 6.3 Astra", "GLM 5.4", "Opus 5.6", ""]);
    }

    #[test]
    fn those_who_need_you_come_first_and_can_be_found_on_the_map() {
        let mut a = App::new(Scene::new("2026-01-05", None));
        a.show(demo::world(), true);
        assert_eq!(a.listed().next().unwrap().1.state, State::Needs);
        a.step(1);
        let id = a.picked.clone().unwrap();
        assert_eq!(a.thread(&id).unwrap().1.state, State::Needs);
        while a.camera.glide(0.02) {}
        a.clock = 100.0;
        let [u, v] = a.person(&id).unwrap().at;
        assert_eq!(a.at(a.camera.project([u, 1.2, v])), Some(id.clone()));
        let mut w = demo::world();
        w.boxes[0].threads.retain(|t| t.id != id);
        a.show(w, true);
        assert_eq!(a.picked, None, "a session that is gone is no longer selected");
    }
}
