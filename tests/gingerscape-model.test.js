// node --test tests/*.test.js  (or: bun test tests/)
const assert = require("node:assert/strict")
const { test } = require("node:test")
const fs = require("node:fs")
const path = require("node:path")
const vm = require("node:vm")

const root = path.join(__dirname, "..")
const file = path.join(root, "omarchy/.config/omarchy/plugins/ruttydm.gingerscape/Model.js")
const source = fs.readFileSync(file, "utf8").replace(/^\.pragma library\s*$/m, "")
const sandbox = { module: { exports: {} } }
vm.runInNewContext(source, sandbox, { filename: file })
const M = sandbox.module.exports
const plain = x => JSON.parse(JSON.stringify(x))

const NOW = Date.parse("2026-01-05T10:12:00Z") / 1000
const thread = (id, state, more) => ({ id, project: "p", title: "Thread " + id, model: "claude-opus-5-6", state, settled: false,
  unread: false, since: "2026-01-05T10:00:00Z", act: "", helpers: [], prs: [], ...more })
const world = {
  v: 1, ts: NOW - 4, counts: { needs: 1, working: 2, helpers: 1, waiting: 1, watching: 1, failed: 0, resting: 7 },
  boxes: [
    { name: "alpha", env: "env-a", online: true, error: "", projects: { p: { title: "Lighthouse", items: 9 } }, threads: [
      thread("a", "working", { act: "smith", helpers: [{ id: "h" }] }),
      thread("b/1:x", "needs", { model: "gpt-6-codex" }),
      thread("c", "waiting"),
      thread("gone", "resting", { settled: true }),
      ...[1, 2, 3, 4, 5, 6, 7].map(n => thread("r" + n, "resting", { since: `2026-01-05T0${n}:12:00Z`, unread: n === 7 }))] },
    { name: "beta", env: "env-b", online: false, error: "No route to host", projects: {}, threads: [
      thread("d", "working", { act: "mine" }),
      thread("e", "watching", { prs: [{ number: 41, watch: true }, { number: 40, watch: false }] })] },
  ],
}

test("the list runs from who needs you to who rests, and hides what you put away", () => {
  const groups = plain(M.groups(world, NOW))
  assert.deepEqual(groups.map(g => [g.title, g.count, g.more]),
    [["Needs you", 1, 0], ["Working", 2, 0], ["Waiting", 1, 0], ["Watching pull requests", 1, 0], ["Resting", 7, 2]])
  const rows = plain(M.flat(groups))
  assert.deepEqual(rows.map(r => r.index), rows.map((_, i) => i))
  assert.deepEqual(rows.map(r => r.line), ["Lighthouse · has a question for you", "Lighthouse · editing files", "Elsewhere · running commands",
    "Lighthouse · waiting on a command for 12 min", "Elsewhere · watching #41", "Lighthouse · finished 3 h ago",
    "Lighthouse · resting, last worked 4 h ago", "Lighthouse · resting, last worked 5 h ago", "Lighthouse · resting, last worked 6 h ago",
    "Lighthouse · resting, last worked 7 h ago"])
  assert.equal(rows[0].url, "t3code://threads/env-a/b%2F1%3Ax")
  assert.equal(rows[1].helpers, 1)
})

test("the bar counts who is at work and who needs you, and nothing once the feed stops", () => {
  assert.equal(M.atWork(world, NOW), "3")
  assert.equal(M.needs(world, NOW), 1)
  assert.equal(M.trouble(world, NOW), "beta isn't answering")
  assert.equal(M.summary(world), "1 needs you · 2 working · 1 helper · 1 waiting · 1 on pull requests")
  assert.match(M.tooltip(world, NOW), /Needs you: Thread b/)
  assert.equal(M.atWork(world, NOW + 60), "")
  assert.equal(M.needs(world, NOW + 60), 0)
  assert.match(M.trouble(world, NOW + 60), /feed has stopped/)
})

test("a missing, half-written or strange file shows nothing", () => {
  for (const text of ["", undefined, "{\"v\":1,\"boxes\":[", "null", "{}"]) assert.equal(M.parse(text), null)
  assert.deepEqual(plain(M.groups(null, NOW)), [])
  assert.equal(M.atWork(null, NOW), "")
  assert.equal(M.trouble(null, NOW), "")
  assert.equal(M.parse(JSON.stringify(world)).boxes.length, 2)
  assert.equal(M.summary({ boxes: [], counts: {} }), "nobody here yet today")
})

test("robes match the map", () => {
  const people = fs.readFileSync(path.join(root, "apps/gingerscape/src/people.rs"), "utf8")
  const models = { Opus: "claude-opus-5-6", Fable: "claude-fable-5", Sonnet: "claude-sonnet-5-6", Gemini: "gemini-3-pro", Gpt: "gpt-6-codex",
    Grok: "grok-5", Glm: "glm-5.4", Other: "kimi" }
  for (const [kit, model] of Object.entries(models)) {
    const color = people.match(new RegExp(`Kit::${kit} => \\(0x([0-9a-f]{6})`))[1]
    assert.equal(M.robe(model), "#" + color, kit)
  }
})

test("the bar shows the widget", () => {
  const shell = JSON.parse(fs.readFileSync(path.join(root, "omarchy/.config/omarchy/shell.json"), "utf8"))
  const manifest = JSON.parse(fs.readFileSync(path.join(path.dirname(file), "manifest.json"), "utf8"))
  assert.ok(shell.bar.layout.left.some(w => w.id === manifest.id))
})
