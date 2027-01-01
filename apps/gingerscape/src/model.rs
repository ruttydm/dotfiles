//! What the feed says: the sessions on every box.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Asked something, or wants an approval.
    Needs,
    Working,
    /// On a command or a helper.
    Waiting,
    /// On a pull request.
    Watching,
    Failed,
    Resting,
}

impl State {
    pub fn title(self) -> &'static str {
        match self {
            State::Needs => "Needs you",
            State::Working => "Working",
            State::Waiting => "Waiting",
            State::Watching => "Watching pull requests",
            State::Failed => "Failed",
            State::Resting => "Resting",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            State::Needs => 0xffd75e,
            State::Working => 0x8fd46a,
            State::Waiting => 0x8fe6f5,
            State::Watching => 0x6fb4f0,
            State::Failed => 0xf0806a,
            State::Resting => 0xa89f8c,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pr {
    pub number: Option<u64>,
    pub url: String,
    pub checks: String,
    pub watch: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Issue {
    pub key: String,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Helper {
    pub id: String,
    pub title: String,
    pub model: String,
    pub items: u64,
    pub act: String,
    pub needs: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thread {
    pub id: String,
    pub project: String,
    pub title: String,
    pub model: String,
    pub state: State,
    #[serde(default)]
    pub items: u64,
    /// What it last did: mine, smith, craft, magic or scout.
    #[serde(default)]
    pub act: String,
    #[serde(default)]
    pub settled: bool,
    /// Finished, and not looked at since.
    #[serde(default)]
    pub unread: bool,
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub prs: Vec<Pr>,
    #[serde(default)]
    pub issues: Vec<Issue>,
    #[serde(default)]
    pub helpers: Vec<Helper>,
}

impl Thread {
    /// On the map: everything except what you put away.
    pub fn shown(&self) -> bool {
        !(self.settled && matches!(self.state, State::Resting | State::Failed))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub title: String,
    /// Things done today: messages, commands, edits.
    pub items: u64,
}

/// One box, as its collector prints it and the feed keeps it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Machine {
    pub name: String,
    /// T3's id for the box, which links to its sessions need.
    pub env: String,
    pub online: bool,
    pub error: String,
    pub projects: BTreeMap<String, Project>,
    pub threads: Vec<Thread>,
}

impl Machine {
    pub fn project(&self, t: &Thread) -> String {
        self.projects.get(&t.project).map_or_else(|| "Elsewhere".to_string(), |p| p.title.clone())
    }

    /// Opens a session in the T3 app.
    pub fn link(&self, t: &Thread) -> String {
        format!("t3code://threads/{}/{}", encode(&self.env), encode(&t.id))
    }
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// How many sessions are in each state, for the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counts {
    pub needs: usize,
    pub working: usize,
    pub helpers: usize,
    pub waiting: usize,
    pub watching: usize,
    pub failed: usize,
    pub resting: usize,
}

/// The file the feed writes and everything else reads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    pub v: u32,
    pub ts: i64,
    pub counts: Counts,
    pub boxes: Vec<Machine>,
}

impl World {
    pub fn threads(&self) -> impl Iterator<Item = (&Machine, &Thread)> {
        self.boxes.iter().flat_map(|b| b.threads.iter().map(move |t| (b, t)))
    }

    pub fn count(&mut self) {
        let mut c = Counts::default();
        for (_, t) in self.threads().filter(|(_, t)| t.shown()) {
            *match t.state {
                State::Needs => &mut c.needs,
                State::Working => &mut c.working,
                State::Waiting => &mut c.waiting,
                State::Watching => &mut c.watching,
                State::Failed => &mut c.failed,
                State::Resting => &mut c.resting,
            } += 1;
            c.helpers += t.helpers.len();
        }
        self.counts = c;
    }

    /// Work done today in each project, by title: the same project on two boxes is one town.
    pub fn work(&self) -> BTreeMap<String, u64> {
        let mut all = BTreeMap::new();
        for p in self.boxes.iter().flat_map(|b| b.projects.values()) {
            *all.entry(p.title.clone()).or_default() += p.items;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_the_exact_session() {
        let m = Machine { env: "e-1".into(), ..Default::default() };
        let t: Thread = serde_json::from_str(r#"{"id":"mcp:launch:a/b","project":"p","title":"T","model":"m","state":"resting"}"#).unwrap();
        assert_eq!(m.link(&t), "t3code://threads/e-1/mcp%3Alaunch%3Aa%2Fb");
        assert_eq!(m.project(&t), "Elsewhere");
    }
}
