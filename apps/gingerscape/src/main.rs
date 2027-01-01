//! Gingerscape: every T3 Code session on every box, as people at work on a map.
//!
//! `gingerscape` opens the window, `gingerscape feed` keeps the picture up to date for it and the
//! bar, and `gingerscape status` prints it in one line.

mod app;
mod camera;
mod demo;
mod feed;
mod geom;
mod gfx;
mod land;
mod model;
mod people;
mod rng;
mod scene;
mod sky;
mod things;
mod ui;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use app::App;
use rune::{AppHandle, AppSpec};
use scene::{Scene, today};

const APP_ID: &str = "biz.gingermedia.gingerscape";

fn map_file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".local/state")))?;
    Some(state.join("gingerscape/map.json"))
}

fn launch() -> App {
    // Pictures never show or touch what is real.
    if rune::is_headless() {
        return App::new(Scene::new("2026-01-05", None));
    }
    let mut app = App::new(Scene::new(&today(), map_file()));
    if let Some((world, live)) = feed::read() {
        app.show(world, live);
    }
    app
}

fn demo(app: &mut App, day: &str, hour: f32) {
    app.scene = Scene::new(day, None);
    app.fixed_hour = Some(hour);
    app.fixed_now = chrono::DateTime::parse_from_rfc3339("2026-01-05T10:12:00Z").ok().map(|t| t.to_utc());
    app.show(demo::world(), true);
}

type Show = (&'static str, fn(&mut App));

const SCENES: &[Show] = &[
    ("day", |s| demo(s, "2026-01-05", 11.0)),
    ("other-day", |s| demo(s, "2026-01-07", 11.0)),
    ("night", |s| demo(s, "2026-01-06", 22.0)),
    ("dusk", |s| demo(s, "2026-01-09", 17.3)),
    ("picked", |s| {
        demo(s, "2026-01-05", 11.0);
        s.pick("t1", true);
        s.camera.now = s.camera.to;
    }),
    ("offline", |s| {
        demo(s, "2026-01-05", 11.0);
        s.world.boxes[1].online = false;
        s.world.boxes[1].error = "No route to host".into();
        s.pick("t5", false);
    }),
    ("empty", |_| {}),
    // What is on the boxes now, for a look from a terminal.
    ("real", |s| {
        if let Some((w, live)) = feed::read() {
            s.scene = Scene::new(&today(), map_file());
            s.show(w, live);
        }
    }),
];

/// Shows new pictures as the feed writes them, and is the feed when there is none.
fn follow(app: AppHandle<App>) {
    std::thread::spawn(|| {
        loop {
            feed::run().ok();
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    std::thread::spawn(move || {
        let mut seen: Option<SystemTime> = None;
        let mut was_live = false;
        let mut day = today();
        loop {
            std::thread::sleep(Duration::from_millis(400));
            if day != today() {
                day = today();
                app.update(|s, _| s.new_day(Scene::new(&today(), map_file())));
            }
            let at = std::fs::metadata(feed::file()).and_then(|m| m.modified()).ok();
            let alive = at.and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(30));
            if at == seen && alive == was_live {
                continue;
            }
            (seen, was_live) = (at, alive);
            if let Some((world, live)) = feed::read() {
                app.update_if(move |s, _| {
                    // The time alone is no reason to draw the window again.
                    if s.live == live && s.world.boxes == world.boxes {
                        return false;
                    }
                    s.show(world, live);
                    true
                });
            }
        }
    });
}

fn status() -> ExitCode {
    let Some((w, live)) = feed::read() else {
        eprintln!("Nothing yet. Start the feed with: gingerscape feed");
        return ExitCode::FAILURE;
    };
    let c = w.counts;
    println!(
        "{} need you, {} working with {} helpers, {} waiting, {} on pull requests, {} failed, {} resting{}",
        c.needs, c.working, c.helpers, c.waiting, c.watching, c.failed, c.resting, if live { "" } else { " (old: the feed has stopped)" }
    );
    for b in &w.boxes {
        let state = if b.online { format!("{} sessions today", b.threads.len()) } else { format!("not answering: {}", b.error) };
        println!("{}: {state}", if b.name.is_empty() { "this laptop" } else { &b.name });
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("feed") => {
            return match feed::run() {
                Ok(()) => {
                    eprintln!("Another feed is running.");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("The feed stopped: {e}");
                    ExitCode::FAILURE
                }
            };
        }
        Some("status") => return status(),
        Some("--help" | "-h") => {
            println!("gingerscape          open the map\ngingerscape feed     keep it up to date for the map and the bar\ngingerscape status   say who is doing what");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    // A second launch shows the window that is already open. Pictures are runs of their own.
    if !std::env::args().any(|a| a == "--snap") && !rune::single_instance(APP_ID) {
        return ExitCode::SUCCESS;
    }
    rune::text::add_static_font(include_bytes!("../assets/Jersey15-Regular.ttf"));
    let spec = AppSpec { min_size: Some((720.0, 460.0)), scenes: SCENES, poll: Some(App::poll), on_key: Some(App::key), ..AppSpec::new("Gingerscape", (1280.0, 820.0), launch, ui::view) };
    let app = rune::App::new(spec).app_id(APP_ID).compositor(gfx::Painter::default()).ambient_fps(30.0).unfocused_fps(20.0);
    let handle = app.handle();
    app.on_ready(move |_| follow(handle.clone())).run();
    ExitCode::SUCCESS
}
