.pragma library

// The file `gingerscape feed` keeps (apps/gingerscape/src/model.rs), turned into what the bar
// and its dropdown show. No I/O here, so node can test it.

// nf-md-pickaxe
var ICON = String.fromCodePoint(0xF08B7)
// The feed writes at least every 10 seconds. After this many it has stopped.
var STALE = 30
// Resting sessions are only worth a few rows; the map has them all.
var RESTING = 5

var STATES = [
  { id: "needs", title: "Needs you", color: "#ffd75e" },
  { id: "working", title: "Working", color: "#8fd46a" },
  { id: "waiting", title: "Waiting", color: "#8fe6f5" },
  { id: "watching", title: "Watching pull requests", color: "#6fb4f0" },
  { id: "failed", title: "Failed", color: "#f0806a" },
  { id: "resting", title: "Resting", color: "#a89f8c" }
]

var ACTS = {
  mine: "running commands",
  smith: "editing files",
  craft: "using tools",
  magic: "thinking",
  scout: "searching"
}

// The robe each model family wears on the map (people.rs).
var ROBES = [
  [/opus/, "#c8622d"],
  [/fable|mythos/, "#ece6d8"],
  [/claude|sonnet|haiku/, "#d98a52"],
  [/gemini/, "#3f6fc4"],
  [/gpt|codex/, "#3c9a78"],
  [/grok/, "#3a3a40"],
  [/glm/, "#8a62b8"]
]

function robe(model) {
  var m = String(model || "").toLowerCase()
  for (var i = 0; i < ROBES.length; i++) if (ROBES[i][0].test(m)) return ROBES[i][1]
  return "#9a9488"
}

function parse(text) {
  if (!text) return null
  try {
    var world = JSON.parse(text)
    return world && world.boxes instanceof Array ? world : null
  } catch (e) {
    return null
  }
}

function alive(world, now) {
  return !!world && Math.abs(now - Number(world.ts || 0)) < STALE
}

function plural(n, one) {
  return n + " " + one + (n === 1 ? "" : "s")
}

function age(since, now) {
  var then = Date.parse(since || "") / 1000
  if (isNaN(then)) return ""
  var min = Math.floor((now - then) / 60)
  if (min < 1) return "just now"
  if (min < 60) return min + " min"
  if (min < 1440) return Math.floor(min / 60) + " h"
  return Math.floor(min / 1440) + " d"
}

function ago(text) {
  return text === "just now" ? text : text + " ago"
}

function doing(t, now) {
  var a = age(t.since, now)
  var helpers = (t.helpers || []).length
  switch (t.state) {
  case "needs":
    return "has a question for you"
  case "working":
    return ACTS[t.act] || "working"
  case "waiting":
    if (helpers) return "waiting on " + plural(helpers, "helper")
    return "waiting on a command" + (a && a !== "just now" ? " for " + a : "")
  case "watching":
    var prs = (t.prs || []).filter(function(p) { return p.watch && p.number }).map(function(p) { return "#" + p.number })
    return "watching " + (prs.length ? prs.join(", ") : "a pull request")
  case "failed":
    return a ? "failed " + ago(a) : "failed"
  }
  if (!a) return "resting"
  return (t.unread ? "finished " : "resting, last worked ") + ago(a)
}

// Put away in T3, and nothing going on.
function hidden(t) {
  return !!t.settled && (t.state === "resting" || t.state === "failed")
}

function link(env, id) {
  return "t3code://threads/" + encodeURIComponent(env) + "/" + encodeURIComponent(id)
}

// [{title, color, count, more, rows: [{index, title, line, helpers, robe, url}]}], in the order of STATES.
function groups(world, now) {
  if (!world) return []
  var by = {}
  world.boxes.forEach(function(box) {
    (box.threads || []).forEach(function(t) {
      if (hidden(t)) return
      var project = (box.projects || {})[t.project]
      var row = {
        title: t.title,
        line: [project ? project.title : "Elsewhere", doing(t, now)].join(" · "),
        helpers: (t.helpers || []).length,
        robe: robe(t.model),
        since: Date.parse(t.since || "") || 0,
        url: link(box.env || "", t.id)
      }
      if (by[t.state]) by[t.state].push(row)
      else by[t.state] = [row]
    })
  })
  var out = [], index = 0
  STATES.forEach(function(s) {
    var rows = by[s.id]
    if (!rows) return
    rows.sort(function(a, b) { return b.since - a.since || (a.title < b.title ? -1 : 1) })
    var shown = s.id === "resting" ? rows.slice(0, RESTING) : rows
    shown.forEach(function(r) { r.index = index++ })
    out.push({ title: s.title, color: s.color, count: rows.length, more: rows.length - shown.length, rows: shown })
  })
  return out
}

function flat(groups) {
  return groups.reduce(function(all, g) { return all.concat(g.rows) }, [])
}

function counts(world) {
  return (world && world.counts) || {}
}

// The number on the bar: who is at work, helpers included. Empty when nobody is.
function atWork(world, now) {
  if (!alive(world, now)) return ""
  var c = counts(world), n = (c.working || 0) + (c.helpers || 0)
  return n ? String(n) : ""
}

function needs(world, now) {
  return alive(world, now) ? counts(world).needs || 0 : 0
}

function summary(world) {
  var c = counts(world), parts = []
  if (c.needs) parts.push(c.needs === 1 ? "1 needs you" : c.needs + " need you")
  if (c.working) parts.push(c.working + " working")
  if (c.helpers) parts.push(plural(c.helpers, "helper"))
  if (c.waiting) parts.push(c.waiting + " waiting")
  if (c.watching) parts.push(c.watching + " on pull requests")
  if (c.failed) parts.push(c.failed + " failed")
  if (!parts.length) parts.push(c.resting ? "everyone is resting" : "nobody here yet today")
  return parts.join(" · ")
}

// What is wrong, in one line; empty when all is well.
function trouble(world, now) {
  if (!world) return ""
  if (!alive(world, now)) return "The feed has stopped. Start it with: systemctl --user restart gingerscape"
  return world.boxes.filter(function(b) { return !b.online && b.error }).map(function(b) {
    return (b.name || "This machine") + " isn't answering"
  }).join(" · ")
}

function tooltip(world, now) {
  var lines = ["T3 Code: " + summary(world)], bad = trouble(world, now)
  groups(world, now).forEach(function(g) {
    if (g.title === "Needs you") g.rows.forEach(function(r) { lines.push("Needs you: " + r.title) })
  })
  if (bad) lines.push(bad)
  return lines.join("\n")
}

if (typeof module !== "undefined") {
  module.exports = { age: age, alive: alive, atWork: atWork, doing: doing, flat: flat, groups: groups, link: link,
    needs: needs, parse: parse, robe: robe, summary: summary, tooltip: tooltip, trouble: trouble }
}
