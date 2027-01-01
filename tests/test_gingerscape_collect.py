"""python3 -m unittest discover -s tests"""
import importlib.util
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "apps/gingerscape/assets/collect.py"
spec = importlib.util.spec_from_file_location("collect", SCRIPT)
collect = importlib.util.module_from_spec(spec)
spec.loader.exec_module(collect)

P = collect.P
SCHEMA = f"""
create table {P}threads (thread_id text, project_id text, title text, updated_at text, payload_json text, deleted_at text, archived_at text);
create table {P}runs (thread_id text, status text, completed_at text, ordinal integer);
create table {P}runtime_requests (thread_id text, kind text, status text, resolved_at text);
create table {P}subagents (thread_id text, child_thread_id text, status text);
create table {P}provider_threads (thread_id text, provider_thread_id text, payload_json text);
create table {P}turn_items (thread_id text, type text, ordinal integer, updated_at text);
create table projection_projects (project_id text, title text, workspace_root text);
insert into projection_projects values ('p', 'Lighthouse', '/x/lighthouse'), ('q', null, '/x/teashop'), ('unused', 'Unused', '/x');
"""
NOW = 1767607920  # 2026-01-05T10:12:00Z
TODAY, YESTERDAY = "2026-01-05T09:00:00.000Z", "2026-01-04T09:00:00.000Z"


class Collect(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "statev2.sqlite")
        self.db = sqlite3.connect(self.path)
        self.addCleanup(self.db.close)
        self.db.executescript(SCHEMA)

    def put(self, table, *values):
        self.db.execute("insert into %s values (%s)" % (table, ",".join("?" * len(values))), values)

    def thread(self, tid, run=None, project="p", at=TODAY, model="claude-opus-5-6", **payload):
        self.put(P + "threads", tid, project, tid.title(), at, json.dumps(dict(modelSelection=dict(model=model), **payload)), None, None)
        if run:
            self.put(P + "runs", tid, run, None if run in ("running", "waiting") else at, 1)

    def item(self, tid, kind, at=TODAY):
        n = self.db.execute("select count(*) from %sturn_items" % P).fetchone()[0]
        self.put(P + "turn_items", tid, kind, n, at)

    def see(self, now=NOW, box=None):
        self.db.commit()
        seen = (box or collect.Collector(self.path)).collect(now)
        return seen, {t["id"]: t for t in seen["threads"]}

    def test_every_state(self):
        child = lambda root: dict(lineage=dict(relationshipToParent="subagent", rootThreadId=root, parentThreadId=root))
        pr = dict(number=41, url="https://example.com/41", snapshot=dict(state="open", checksState="pending"))
        self.thread("works", "running")
        self.thread("asks", "running")
        self.put(P + "runtime_requests", "asks", "user_input", "pending", None)
        self.thread("answered", "running")
        self.put(P + "runtime_requests", "answered", "user_input", "resolved", None)
        self.thread("leads", "waiting")
        self.thread("helper", "running", model="gemini-3-pro", **child("leads"))
        self.put(P + "subagents", "leads", "helper", "running")
        self.thread("led", "waiting")
        self.thread("stuck", "running", **child("led"))
        self.put(P + "runtime_requests", "stuck", "approval", "pending", None)
        self.thread("builds", "completed", activeProviderThreadId="now")
        self.put(P + "provider_threads", "builds", "now", json.dumps(dict(pendingBackgroundTasks=[dict(description="cargo build")])))
        self.thread("built", "completed", activeProviderThreadId="now")
        self.put(P + "provider_threads", "built", "old", json.dumps(dict(pendingBackgroundTasks=[dict(description="stale")])))
        self.thread("watches", "completed", at=YESTERDAY, pullRequests=[dict(pr, watch=dict(since="x"))])
        self.thread("has-a-pr", "completed", pullRequests=[pr])
        self.thread("broke", "failed")
        self.thread("away", "failed", snoozedUntil="2026-01-06T00:00:00.000Z")
        self.thread("settled", "completed", settledOverride="settled")
        self.thread("read", "completed", lastVisitedAt="2026-01-05T09:30:00.000Z")
        self.thread("old", "completed", at=YESTERDAY)
        seen, by = self.see()
        self.assertEqual({i: t["state"] for i, t in by.items()}, {
            "works": "working", "asks": "needs", "answered": "working", "leads": "waiting", "led": "needs", "builds": "waiting",
            "built": "resting", "watches": "watching", "has-a-pr": "resting", "broke": "failed", "away": "resting", "settled": "resting",
            "read": "resting"})
        self.assertEqual([(h["id"], h["model"], h["needs"]) for h in by["leads"]["helpers"]], [("helper", "gemini-3-pro", False)])
        self.assertTrue(by["led"]["helpers"][0]["needs"])
        self.assertEqual(by["builds"]["tasks"], ["cargo build"])
        self.assertEqual(by["watches"]["prs"], [dict(number=41, url="https://example.com/41", checks="pending", watch=True)])
        self.assertEqual([i for i, t in by.items() if t["settled"]], ["away", "settled"])
        self.assertEqual((by["built"]["unread"], by["read"]["unread"]), (True, False))
        self.assertEqual(list(seen["projects"]), ["p"])

    def test_work_is_counted_from_midnight_where_you_are(self):
        self.thread("a", "running")
        self.thread("b", "completed", project="q")
        for at in ("2026-01-03T12:00:00.000Z", "2026-01-04T22:30:00.000Z", "2026-01-04T23:30:00.000Z", TODAY):
            self.item("a", "reasoning", at)
        self.item("b", "file_change")
        self.item("a", "command_execution")
        self.item("a", "user_message")
        seen, by = self.see()
        self.assertEqual((by["a"]["items"], by["a"]["act"], by["b"]["act"]), (3, "mine", ""))
        self.assertEqual(seen["projects"], {"p": dict(title="Lighthouse", items=3), "q": dict(title="teashop", items=1)})
        collect.OFFSET = 3600
        self.addCleanup(setattr, collect, "OFFSET", 0)
        self.assertEqual(self.see()[1]["a"]["items"], 4)

    def test_counts_follow_new_work_and_a_new_day(self):
        self.thread("a", "running")
        self.item("a", "file_change")
        self.db.commit()
        box = collect.Collector(self.path)
        self.assertEqual(self.see(box=box)[1]["a"]["items"], 1)
        self.item("a", "file_change")
        self.assertEqual(self.see(box=box)[1]["a"]["items"], 2)
        self.assertEqual(self.see(NOW + 86400, box)[1]["a"]["items"], 0)

    def run_it(self, home):
        return subprocess.run([sys.executable, "-"], input="ONCE = True\n" + SCRIPT.read_text(), capture_output=True, text=True,
                              env=dict(os.environ, GINGERSCAPE_T3=home), timeout=20)

    def test_it_runs_from_stdin_and_writes_nothing(self):
        self.thread("a", "running", at=collect.iso(time.time()))
        self.db.commit()
        Path(self.dir.name, "environment-id").write_text("env-1\n")
        before = sorted(os.listdir(self.dir.name)), Path(self.path).read_bytes()
        out = self.run_it(self.dir.name)
        said = json.loads(out.stdout)
        self.assertEqual((said["env"], said["threads"][0]["id"], out.stderr), ("env-1", "a", ""))
        self.assertEqual((sorted(os.listdir(self.dir.name)), Path(self.path).read_bytes()), before)

    def test_it_says_what_is_wrong(self):
        with tempfile.TemporaryDirectory() as empty:
            self.assertIn("no sessions", json.loads(self.run_it(empty).stdout)["error"])
        self.db.execute("drop table %sruns" % P)
        self.db.commit()
        self.assertIn("database changed", json.loads(self.run_it(self.dir.name).stdout)["error"])


if __name__ == "__main__":
    unittest.main()
