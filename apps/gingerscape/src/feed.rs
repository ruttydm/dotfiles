//! Keeps one file with the state of every session on every box.
//!
//! It runs `assets/collect.py` on this laptop and, over SSH, on each box named in
//! `~/.config/gingerscape/boxes`, and merges what they print. One feed runs at a time: the user
//! service, or the window when there is no service. Everything else only reads the file.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::model::{Machine, World};

const COLLECTOR: &str = include_str!("../assets/collect.py");
/// Rewritten at least this often, so a reader can tell a quiet feed from a dead one.
const BEAT: Duration = Duration::from_secs(10);
/// How long a box that stopped answering keeps its people on the map.
const LINGER: Duration = Duration::from_secs(90);

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

pub fn dir() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).or_else(|| {
        // A shell over SSH may not have it set.
        let dir = PathBuf::from(format!("/run/user/{}", fs::metadata(home()).ok()?.uid()));
        dir.is_dir().then_some(dir)
    });
    run.unwrap_or_else(|| home().join(".cache")).join("gingerscape")
}

pub fn file() -> PathBuf {
    dir().join("state.json")
}

pub fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home().join(".config"), PathBuf::from).join("gingerscape/boxes")
}

/// The boxes to ask: this machine, then each SSH host in the config file.
pub fn hosts(text: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    for line in text.lines() {
        let host = line.split('#').next().unwrap_or("").trim();
        // A host is a name, never an option for ssh.
        if !host.is_empty() && !host.starts_with('-') && !host.contains(char::is_whitespace) && !all.iter().any(|h| h == host) {
            all.push(host.to_string());
        }
    }
    all
}

/// A line from a collector: a full picture, a sign of life or a problem.
#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    host: String,
    #[serde(default)]
    beat: Option<i64>,
    #[serde(default)]
    error: String,
    #[serde(flatten)]
    machine: Machine,
}

enum News {
    Line(Box<Line>),
    Gone(String),
}

fn script() -> String {
    let offset = chrono::Local::now().offset().local_minus_utc();
    format!("OFFSET = {offset}\n{COLLECTOR}")
}

/// Asks one box until it stops answering. Says why it stopped.
fn ask(host: &str, tell: &mut impl FnMut(Line) -> bool) -> String {
    let mut cmd = if host.is_empty() {
        let mut c = Command::new("python3");
        c.arg("-");
        c
    } else {
        let mut c = Command::new("ssh");
        c.args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=2"]);
        // Its own connection: one shared with your terminals would take them along when the feed stops.
        c.args(["-o", "ControlMaster=no", "-o", "ControlPath=none"]);
        c.args(["-o", "ClearAllForwardings=yes", "-o", "LogLevel=ERROR", "-o", "RemoteCommand=none", "--", host, "python3", "-"]);
        c
    };
    let mut child = match cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return e.to_string(),
    };
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(script().as_bytes()).ok();
    }
    let errors = child.stderr.take().map(|e| {
        std::thread::spawn(move || {
            let mut text = String::new();
            e.take(64 * 1024).read_to_string(&mut text).ok();
            text
        })
    });
    for line in child.stdout.take().into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
        if let Ok(line) = serde_json::from_str::<Line>(&line)
            && !tell(line)
        {
            break;
        }
    }
    child.kill().ok();
    child.wait().ok();
    let said = errors.and_then(|e| e.join().ok()).unwrap_or_default();
    said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("The connection closed").trim().chars().take(160).collect()
}

fn keep_asking(at: usize, host: &str, to: &Sender<(usize, News)>) {
    let mut wait = Duration::from_secs(3);
    loop {
        let began = Instant::now();
        let mut problem = String::new();
        let why = ask(host, &mut |line| {
            problem.clone_from(&line.error);
            to.send((at, News::Line(Box::new(line)))).is_ok()
        });
        if to.send((at, News::Gone(if problem.is_empty() { why } else { problem }))).is_err() {
            return;
        }
        wait = if began.elapsed() > Duration::from_secs(60) { Duration::from_secs(3) } else { (wait * 2).min(Duration::from_secs(60)) };
        std::thread::sleep(wait);
    }
}

fn save(path: &Path, world: &World) -> std::io::Result<()> {
    let tmp = path.with_extension("new");
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    f.write_all(&serde_json::to_vec(world)?)?;
    drop(f);
    fs::rename(tmp, path)
}

/// Runs the feed unless another one does. Returns only then, or when it cannot write.
pub fn run() -> std::io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir())?;
    let lock = File::create(dir().join("lock"))?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    let hosts = hosts(&fs::read_to_string(config()).unwrap_or_default());
    let mut world = World { v: 1, ..World::default() };
    world.boxes = hosts.iter().map(|h| Machine { name: h.clone(), ..Machine::default() }).collect();
    let (to, news) = channel();
    for (at, host) in hosts.into_iter().enumerate() {
        let to = to.clone();
        std::thread::spawn(move || keep_asking(at, &host, &to));
    }
    let mut left: Vec<Option<Instant>> = vec![None; world.boxes.len()];
    let mut saved = Instant::now() - BEAT;
    loop {
        let mut next = match news.recv_timeout(BEAT.saturating_sub(saved.elapsed())) {
            Ok(n) => Some(n),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        let mut changed = false;
        // Boxes often speak at once, so gather for a moment.
        while let Some((at, n)) = next {
            changed |= hear(&mut world.boxes[at], &mut left[at], n);
            next = news.recv_timeout(Duration::from_millis(120)).ok();
        }
        for (b, gone) in world.boxes.iter_mut().zip(&mut left) {
            if gone.is_some_and(|t| t.elapsed() > LINGER) {
                (*gone, changed) = (None, true);
                b.threads.clear();
            }
        }
        if changed || saved.elapsed() >= BEAT {
            world.count();
            world.ts = chrono::Utc::now().timestamp();
            save(&file(), &world)?;
            saved = Instant::now();
        }
    }
}

/// Takes in news from a box; true when there is something new to show.
fn hear(b: &mut Machine, left: &mut Option<Instant>, news: News) -> bool {
    match news {
        News::Line(line) => {
            *left = None;
            if line.beat.is_some() {
                let was = std::mem::replace(&mut b.online, true);
                return !was;
            }
            let name = if b.name.is_empty() { line.host } else { std::mem::take(&mut b.name) };
            let (online, error) = (line.error.is_empty(), line.error);
            *b = Machine { name, online, error, ..line.machine };
            true
        }
        News::Gone(why) => {
            let new = b.online || b.error != why;
            (b.online, b.error) = (false, why);
            if new && left.is_none() {
                *left = Some(Instant::now());
            }
            new
        }
    }
}

/// The last picture, and whether the feed behind it is alive.
pub fn read() -> Option<(World, bool)> {
    let world: World = serde_json::from_slice(&fs::read(file()).ok()?).ok()?;
    let fresh = (chrono::Utc::now().timestamp() - world.ts).abs() < 30;
    Some((world, fresh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_come_from_the_file_and_never_become_options() {
        assert_eq!(hosts("# my boxes\none\n two # big\n-oProxyCommand=x\none\nbad host\n"), ["", "one", "two"]);
        assert_eq!(hosts(""), [""]);
    }

    #[test]
    fn a_box_that_goes_quiet_keeps_its_sessions_for_a_while() {
        let line = r#"{"v":1,"host":"alpha","env":"e","ts":1,"projects":{"p":{"title":"One","items":4}},"threads":[{"id":"t","project":"p","title":"T","model":"m","state":"working","act":"mine"}]}"#;
        let (mut b, mut left) = (Machine::default(), None);
        assert!(hear(&mut b, &mut left, News::Line(Box::new(serde_json::from_str(line).unwrap()))));
        assert_eq!((b.name.as_str(), b.online, b.threads.len()), ("alpha", true, 1));
        assert!(!hear(&mut b, &mut left, News::Line(Box::new(serde_json::from_str(r#"{"v":1,"beat":5}"#).unwrap()))));
        assert!(hear(&mut b, &mut left, News::Gone("no route".into())));
        assert_eq!((b.online, b.threads.len(), left.is_some()), (false, 1, true));
        assert!(!hear(&mut b, &mut left, News::Gone("no route".into())));
    }
}
