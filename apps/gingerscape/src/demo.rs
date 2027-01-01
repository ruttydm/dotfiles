//! Made-up sessions, for pictures and tests.

use crate::model::{Counts, Helper, Issue, Machine, Pr, Project, State, Thread, World};

fn thread(id: &str, project: &str, title: &str, model: &str, state: State, act: &str) -> Thread {
    Thread {
        id: id.into(), project: project.into(), title: title.into(), model: model.into(), state, items: 40, act: act.into(), settled: false,
        unread: false, since: "2026-01-05T10:00:00.000Z".into(), tasks: vec![], prs: vec![], issues: vec![], helpers: vec![],
    }
}

pub fn world() -> World {
    let h = |id: &str, model: &str, act: &str| Helper {
        id: id.into(), title: format!("Check part {id}"), model: model.into(), items: 12, act: act.into(), needs: false,
    };
    use State::*;
    let mut a = Machine { name: "alpha".into(), env: "env-alpha".into(), online: true, ..Machine::default() };
    for (id, title, items) in [
        ("p1", "Lighthouse", 2100), ("p2", "Paper Plane", 640), ("p3", "Tea Shop", 180), ("p4", "Moon Garden", 90), ("p5", "Clockwork", 300),
        ("p6", "Old Library", 20),
    ] {
        a.projects.insert(id.into(), Project { title: title.into(), items });
    }
    a.threads = vec![
        Thread {
            helpers: vec![h("h1", "gemini-4", "mine"), h("h2", "gemini-4", "smith"), h("h3", "gemini-4", "craft"), h("h4", "claude-haiku-5-5", "scout")],
            issues: vec![Issue { key: "DEMO-12".into(), title: "Rebuild the lamp room".into(), url: String::new() }],
            ..thread("t1", "p1", "Rebuild the lamp room", "claude-opus-5-6", Working, "craft")
        },
        thread("t2", "p1", "Paint the stairs", "gpt-6.3", Working, "mine"),
        Thread { tasks: vec!["Wait for the tests".into()], ..thread("t3", "p1", "Foghorn timing", "claude-opus-5-6", Waiting, "") },
        thread("t4", "p2", "Fold better wings", "claude-opus-5-6", Working, "smith"),
        Thread {
            prs: vec![Pr { number: Some(41), url: String::new(), checks: "pending".into(), watch: true }],
            ..thread("t5", "p2", "Glide further", "claude-sonnet-5-6", Watching, "")
        },
        thread("t6", "p3", "Which cups should we order?", "claude-opus-5-6", Needs, ""),
        Thread { unread: true, ..thread("t7", "p3", "New menu", "gemini-4", Resting, "") },
        thread("t8", "p4", "Plant the night flowers", "zai/glm-5.4", Working, "magic"),
        thread("t9", "p5", "Oil the gears", "grok-5", Failed, ""),
        thread("t10", "p5", "Count the teeth", "gpt-6.3", Resting, ""),
    ];
    let b = Machine {
        name: "beta".into(), env: "env-beta".into(), online: true,
        projects: [("q1".into(), Project { title: "Lighthouse".into(), items: 60 })].into(),
        threads: vec![thread("u1", "q1", "Polish the lens", "claude-fable-5-2", Working, "magic")],
        ..Machine::default()
    };
    let mut w = World { v: 1, ts: 0, counts: Counts::default(), boxes: vec![a, b] };
    w.count();
    w
}
