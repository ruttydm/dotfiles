//! What floats over the map: names, the list and the card of whoever you picked.

use rune::{Color, Cursor, Cx, Drag, El, Family, Phase, ScrollSpec, TextStyle, Tx, col, el, row, text};

use crate::app::{App, launch, model_name};
use crate::gfx;
use crate::model::{Machine, State, Thread};
use crate::people::Kit;
use crate::scene::Act;

pub const LIST_W: f32 = 312.0;
pub const PIXEL: &str = "Jersey 15";

const STONE: u32 = 0x231f19;
const EDGE: u32 = 0x4d4434;
const TEXT: u32 = 0xf3ead6;
const MUTED: u32 = 0xb5aa94;
const GOLD: u32 = 0xf1c453;
const INK: u32 = 0x241c08;

fn c(hex: u32) -> Color {
    Color::srgb(hex)
}

fn pixel(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).family(Family::Named(PIXEL))
}

fn body(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).features("'tnum' 1")
}

fn panel(e: El) -> El {
    e.fill(c(STONE).alpha(0.93)).border(1.0, c(EDGE)).radius(8.0).cursor(Cursor::Default)
}

pub fn view(app: &App, _: &mut Cx<App>) -> El {
    let map = rune::effect(gfx::SLOT)
        .key("map")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .label("Map of every session")
        .on_layout(|s: &mut App, r: [f32; 4]| s.resize([r[2], r[3]]))
        .cursor(if app.hover.is_some() { Cursor::Pointer } else { Cursor::Default })
        .on_hover_change(|s: &mut App, on, _| {
            if !on {
                s.hover = None;
            }
        })
        .on_pointer_move_local(|s: &mut App, e, tx: &mut Tx| {
            let now = if e.pressing { None } else { s.at([e.x, e.y]) };
            if now == s.hover {
                tx.live_only();
            } else {
                s.hover = now;
            }
        })
        .on_drag(|s: &mut App, d: &mut Drag, _| match d.phase {
            Phase::Down => d.data_xy = [0.0, 0.0],
            Phase::Move => {
                // A click may shake a little.
                if d.dx.hypot(d.dy) > 4.0 || d.data_xy != [0.0, 0.0] {
                    if d.press_mods.shift {
                        s.camera.now.turn -= (d.dx - d.data_xy[0]) * 0.006;
                        s.camera.to.turn = s.camera.now.turn;
                    } else {
                        s.camera.pan(d.dx - d.data_xy[0], d.dy - d.data_xy[1]);
                    }
                    d.data_xy = [d.dx, d.dy];
                }
            }
            Phase::Up => {
                if d.data_xy == [0.0, 0.0] && !d.cancelled {
                    let hit = s.at([d.x, d.y]);
                    if let (2, Some(id)) = (d.clicks, &hit)
                        && let Some(t) = s.person(id).map(|p| p.thread.clone())
                    {
                        s.open(&t);
                    }
                    s.picked = hit;
                }
            }
        })
        .on_wheel(|s: &mut App, e, _| {
            if e.precise && !e.mods.ctrl {
                s.camera.pan(e.dx, e.dy);
            } else {
                s.camera.zoom((e.dy * 0.004).exp().clamp(0.6, 1.6), [e.x, e.y], e.precise);
            }
            true
        })
        .on_magnify(|s: &mut App, e, _| {
            s.camera.zoom((1.0 + e.delta).clamp(0.5, 2.0), [e.x, e.y], true);
            true
        });
    let mut root = el().w_full().h_full().fill(c(crate::land::SEA_COLOR)).child(map).children(names(app)).child(head(app));
    if app.listing() {
        root = root.child(list(app));
    }
    if let Some(card) = app.marked().and_then(|id| card(app, id)) {
        root = root.child(card);
    }
    root
}

/// Names over people and under towns, each moved a little when two would cover each other.
fn names(app: &App) -> Vec<El> {
    let (cam, mut used, mut out) = (&app.camera, Vec::<[f32; 4]>::new(), vec![]);
    let right = cam.size[0] - cam.cover;
    let mut put = |key: String, words: &str, at: [f32; 2], color: u32, size: f32, must: bool| {
        let (w, h) = (words.chars().count() as f32 * size * 0.43 + 8.0, size);
        if at[0] < -w / 2.0 || at[0] > right + w / 2.0 || at[1] < 20.0 || at[1] > cam.size[1] + 10.0 {
            return;
        }
        let x = at[0].clamp(w / 2.0 + 4.0, (right - w / 2.0 - 4.0).max(w / 2.0 + 4.0));
        for k in 0..if must { 9 } else { 5 } {
            // Here, or a line higher, lower, two higher and so on.
            let y = at[1] - ((k + 1) / 2) as f32 * (h + 1.0) * if k % 2 == 1 { 1.0 } else { -1.0 };
            if used.iter().any(|b| (b[0] - x).abs() < (b[2] + w) / 2.0 && (b[1] - y).abs() < (b[3] + h) / 2.0) {
                continue;
            }
            used.push([x, y, w, h]);
            let box_w = w + 40.0;
            out.push(
                el().key(key).inert().a11y_hidden().absolute((x - box_w / 2.0).round(), (y - h * 0.625).round()).w(box_w).justify_center()
                    .child(text(words.to_string()).font(pixel(size)).color(c(color)).nowrap().text_stroke(1.6, Color::BLACK.alpha(0.85))),
            );
            return;
        }
    };
    let close = cam.now.zoom > 11.0;
    let mut people: Vec<_> = app.scene.people.iter().filter(|p| !p.helper || Some(p.id.as_str()) == app.marked()).collect();
    people.sort_by_key(|p| (Some(p.id.as_str()) != app.marked(), p.act != Act::Needs, p.act == Act::Sleep));
    for p in people {
        let must = Some(p.id.as_str()) == app.marked() || p.act == Act::Needs;
        if !must && (!close || p.act == Act::Sleep && cam.now.zoom < 20.0) {
            continue;
        }
        let color = match p.act {
            _ if Some(p.id.as_str()) == app.marked() => 0xffffff,
            Act::Fish | Act::Camp => 0x8fe6f5,
            Act::Sleep => 0xd8d0c0,
            Act::Failed => 0xff9a84,
            _ => 0xffe65a,
        };
        put(format!("name {}", p.id), &short(&p.name, 26), { let [x, y] = cam.project(p.crown()); [x, y - 8.0] }, color, if must { 18.0 } else { 16.0 }, must);
    }
    for t in &app.scene.land.towns {
        let at = cam.project([t.at[0], 0.0, t.at[1]]);
        let y = at[1] + t.r * 0.66 * cam.now.zoom + 10.0;
        put(format!("town {}", t.key), &t.key, [at[0], y], if t.busy { 0xfff4d6 } else { 0xcfc6b2 }, 21.0, true);
    }
    out
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n - 1).collect();
    format!("{}…", cut.trim_end_matches([' ', ':', ',', '-', '(']))
}

/// The map's name and how many are doing what.
fn head(app: &App) -> El {
    let n = app.world.counts;
    let count = |n: usize, one: &str, color: u32| {
        row().items_baseline().gap(5.0).child(text(n.to_string()).font(body(14.0, 600.0)).color(c(color))).child(text(one.to_string()).font(pixel(18.0)).color(c(TEXT)))
    };
    let mut counts = row().flex_wrap().gaps(2.0, 14.0).items_baseline();
    for (k, word, state) in [
        (n.needs, if n.needs == 1 { "needs you" } else { "need you" }, State::Needs),
        (n.working, "working", State::Working),
        (n.helpers, if n.helpers == 1 { "helper" } else { "helpers" }, State::Working),
        (n.waiting, "waiting", State::Waiting),
        (n.watching, "on pull requests", State::Watching),
        (n.failed, "failed", State::Failed),
        (n.resting, "resting", State::Resting),
    ] {
        if k > 0 {
            counts = counts.child(count(k, word, state.color()));
        }
    }
    let mut out = panel(col()).key("head").pin(Some(12.0), Some(12.0), None, None).max_w(app.camera.size[0] - app.camera.cover - 24.0).px(14.0).py(9.0).gap(3.0)
        .child(text(app.scene.land.name()).font(pixel(25.0)).color(c(GOLD)));
    if app.world.boxes.is_empty() {
        return out.child(text("Looking for sessions…").font(body(13.0, 400.0)).color(c(MUTED)));
    }
    out = if app.world.threads().any(|(_, t)| t.shown()) { out.child(counts) } else { out.child(text("Nobody is here yet today.").font(body(13.0, 400.0)).color(c(MUTED))) };
    let quiet: Vec<String> = app.world.boxes.iter().filter(|b| !b.online).map(|b| if b.name.is_empty() { "this laptop".into() } else { b.name.clone() }).collect();
    if !app.live {
        out = out.child(text("This is the last picture. The feed has stopped.").font(body(12.5, 400.0)).color(c(State::Failed.color())));
    } else if !quiet.is_empty() {
        let verb = if quiet.len() == 1 { "isn't" } else { "aren't" };
        let why: Vec<&str> = app.world.boxes.iter().filter(|b| !b.online).map(|b| b.error.as_str()).filter(|e| !e.is_empty()).collect();
        out = out.child(text(format!("{} {verb} answering", quiet.join(" and "))).font(body(12.5, 400.0)).color(c(State::Failed.color())).help(why.join("\n")));
    }
    out
}

fn model_dot(model: &str) -> El {
    el().size(9.0, 9.0).radius(2.0).fill(c(Kit::of(model).color())).border(1.0, Color::WHITE.alpha(0.35))
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// What a session is doing, in a few words.
fn doing(app: &App, t: &Thread) -> String {
    let age = app.age(t);
    let for_age = |s: &str| age.as_ref().map_or_else(|| s.to_string(), |a| if a == "just now" { s.to_string() } else { format!("{s} for {a}") });
    match t.state {
        State::Working => app.person(&t.id).map_or("working", |p| p.act.words()).to_string(),
        State::Needs => "has a question for you".into(),
        State::Waiting if !t.helpers.is_empty() => format!("waiting on {}", plural(t.helpers.len(), "helper")),
        State::Waiting => for_age("waiting on a command"),
        State::Watching => {
            let prs: Vec<String> = t.prs.iter().filter(|p| p.watch).filter_map(|p| p.number.map(|n| format!("#{n}"))).collect();
            format!("watching {}", if prs.is_empty() { "a pull request".into() } else { prs.join(", ") })
        }
        State::Failed => age.map_or("failed".into(), |a| format!("failed {}", ago(&a))),
        State::Resting => age.map_or("resting".into(), |a| format!("{} {}", if t.unread { "finished" } else { "resting, last worked" }, ago(&a))),
    }
}

fn ago(age: &str) -> String {
    if age == "just now" { age.to_string() } else { format!("{age} ago") }
}

fn list(app: &App) -> El {
    let mut rows = col().w_full().pb(12.0);
    let mut last = None;
    for (m, t) in app.listed() {
        if last != Some(t.state) {
            last = Some(t.state);
            let n = app.listed().filter(|o| o.1.state == t.state).count();
            rows = rows.child(
                row().key(format!("state {:?}", t.state)).px(14.0).pt(12.0).pb(3.0).gap(6.0).items_baseline()
                    .child(text(t.state.title()).font(pixel(19.0)).color(c(t.state.color())))
                    .child(text(n.to_string()).font(body(12.0, 500.0)).color(c(MUTED))),
            );
        }
        rows = rows.child(entry(app, m, t));
    }
    panel(col()).key("list").radius(0.0).pin(None, Some(0.0), Some(0.0), Some(0.0)).w(LIST_W)
        .child(col().key("list-rows").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(rows))
}

fn entry(app: &App, m: &Machine, t: &Thread) -> El {
    let on = app.picked.as_deref() == Some(t.id.as_str());
    let (id, twice, over) = (t.id.clone(), t.id.clone(), t.id.clone());
    let mut line = row().w_full().gap(6.0).items_center().child(
        text(format!("{} · {}", m.project(t), doing(app, t))).font(body(12.0, 400.0)).color(c(MUTED)).truncate().grow(1.0).min_w(0.0),
    );
    if t.state == State::Working && !t.helpers.is_empty() {
        line = line.child(text(format!("+{}", t.helpers.len())).font(body(12.0, 600.0)).color(c(State::Working.color())).help(plural(t.helpers.len(), "helper")));
    }
    col().key(format!("entry {}", t.id)).role("button").label(t.title.clone()).focusable(true)
        .w_full().px(14.0).py(6.0).gap(1.0)
        .fill(if on { c(GOLD).alpha(0.16) } else { Color::TRANSPARENT })
        .hover(Color::WHITE.alpha(0.06))
        .on_hover_change(move |s: &mut App, on, _| s.hover = on.then(|| over.clone()).filter(|id| s.person(id).is_some()))
        .on_press(move |s: &mut App| s.pick(&id, true))
        .on_double_press(move |s: &mut App| s.open(&twice))
        .child(
            row().w_full().gap(7.0).items_center().child(model_dot(&t.model))
                .child(text(t.title.clone()).font(body(13.5, if t.unread { 650.0 } else { 500.0 })).color(c(TEXT)).truncate().grow(1.0).min_w(0.0)),
        )
        .child(line.pl(16.0))
}

fn chip(key: String, words: String, color: u32, url: &str) -> El {
    let url = url.to_string();
    let e = row().key(key).px(8.0).h(24.0).items_center().radius(5.0).fill(Color::WHITE.alpha(0.07)).child(text(words).font(body(12.0, 500.0)).color(c(color)).truncate());
    if url.starts_with("https://") {
        e.role("link").focusable(true).hover(Color::WHITE.alpha(0.08)).cursor(Cursor::Pointer).on_press(move |_: &mut App| launch(&url))
    } else {
        e
    }
}

/// The card of whoever is picked, or under the pointer.
fn card(app: &App, id: &str) -> Option<El> {
    let person = app.person(id);
    let (m, t) = app.thread(person.map_or(id, |p| p.thread.as_str()))?;
    let helper = person.filter(|p| p.helper);
    let model = helper.and_then(|h| t.helpers.iter().find(|x| x.id == h.id)).map_or(&t.model, |h| &h.model);
    let note = |s: String| text(s).font(body(13.0, 400.0)).color(c(MUTED)).wrap().w_full();
    let mut out = panel(col()).key(format!("card {id}")).pin(Some(12.0), None, None, Some(12.0)).w((app.camera.size[0] - app.camera.cover - 24.0).min(400.0)).px(14.0).py(13.0).gap(5.0)
        .child(text(helper.map_or_else(|| t.title.clone(), |h| h.name.clone())).font(pixel(22.0)).color(c(TEXT)).max_lines(2).w_full())
        .child(
            row().gap(7.0).items_center().w_full().child(model_dot(model))
                .child(text(format!("{} · {} on {}", model_name(model), m.project(t), m.name)).font(body(13.0, 400.0)).color(c(MUTED)).truncate().min_w(0.0)),
        );
    if let Some(h) = helper {
        out = out.child(note(format!("Helper of “{}”, {}.", t.title, h.act.words())));
    } else {
        let did = if t.items > 0 { format!(", {} today", plural(t.items as usize, "step")) } else { String::new() };
        let mut s = doing(app, t);
        if let Some(first) = s.get(..1) {
            s = first.to_uppercase() + &s[1..];
        }
        out = out.child(text(format!("{s}{did}")).font(body(13.0, 500.0)).color(c(t.state.color())).wrap().w_full());
        for task in t.tasks.iter().take(3) {
            out = out.child(note(format!("On: {task}")).max_lines(2));
        }
        let mut kinds = std::collections::BTreeMap::<String, usize>::new();
        for h in &t.helpers {
            *kinds.entry(model_name(&h.model)).or_default() += 1;
        }
        if !kinds.is_empty() {
            let all: Vec<String> = kinds.iter().map(|(k, n)| if *n == 1 { k.clone() } else { format!("{n} × {k}") }).collect();
            out = out.child(note(format!("{}: {}", plural(t.helpers.len(), "helper"), all.join(", "))));
        }
        let mut chips = row().gap(6.0).flex_wrap().w_full();
        for (i, x) in t.issues.iter().enumerate() {
            chips = chips.child(chip(format!("issue {i}"), x.key.clone(), TEXT, &x.url).help(x.title.clone()));
        }
        for (i, p) in t.prs.iter().enumerate() {
            let (word, color) = match p.checks.as_str() {
                "passing" => (" passing", 0x8fd46a),
                "failing" => (" failing", 0xf0806a),
                "pending" => (" running", 0x8fe6f5),
                _ => ("", TEXT),
            };
            chips = chips.child(chip(format!("pr {i}"), format!("#{}{word}", p.number.unwrap_or(0)), color, &p.url));
        }
        if !t.issues.is_empty() || !t.prs.is_empty() {
            out = out.child(chips.pt(3.0));
        }
    }
    if app.picked.as_deref() == Some(id) {
        let go = t.id.clone();
        out = out.child(
            row().pt(6.0).gap(8.0).child(
                el().key("open").role("button").label("Open in T3").focusable(true).h(32.0).px(14.0).center().radius(6.0).fill(c(GOLD)).hover(Color::WHITE.alpha(0.2))
                    .cursor(Cursor::Pointer).on_press(move |s: &mut App| s.open(&go)).child(text("Open in T3").font(body(13.0, 600.0)).color(c(INK))),
            ),
        );
    }
    Some(out)
}
