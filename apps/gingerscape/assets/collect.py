"""Prints what the T3 Code sessions on this machine are doing, one JSON line per change.

Gingerscape pipes this file to `python3 -`, on this machine or over SSH, and reads the lines. It
only reads T3's own database, needs nothing installed, writes nothing, and stops when its reader
goes away. `OFFSET` (the reader's UTC offset in seconds, so both agree on when a day starts) and
`ONCE` may be set by lines put in front of it.
"""
import json
import os
import socket
import sqlite3
import sys
import time

OFFSET = globals().get("OFFSET", 0)
ONCE = globals().get("ONCE", False)
HOME = os.environ.get("GINGERSCAPE_T3", os.path.expanduser("~/.t3/userdata"))
DB = os.path.join(HOME, "statev2.sqlite")
POLL, BEAT = 2.0, 10.0
P = "orchestration_v2_projection_"
LIVE = "('preparing','starting','running','waiting')"
SHUT = "('resolved','cancelled','canceled','expired','failed','interrupted')"
# What the last thing a session did looks like on the map.
ACTS = {"command_execution": "mine", "file_change": "smith", "dynamic_tool": "craft", "web_search": "scout",
        "file_search": "scout", "subagent": "craft", "todo_list": "magic", "reasoning": "magic",
        "assistant_message": "magic"}


def iso(epoch):
    return time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(epoch))


def day_start(now):
    return (now + OFFSET) // 86400 * 86400 - OFFSET


class Collector:
    def __init__(self, path=DB):
        self.db = sqlite3.connect("file:%s?mode=ro" % path, uri=True, timeout=3)
        self.day, self.first, self.counts = None, 0, {}

    def rows(self, sql, *args):
        return self.db.execute(sql, args).fetchall()

    def first_item(self, since):
        """The first item of the day. Items are stored in the order they happened."""
        low, high = 0, (self.rows("select max(rowid) from %sturn_items" % P)[0][0] or 0) + 1
        while low < high:
            mid = (low + high) // 2
            row = self.rows("select rowid, updated_at from %sturn_items where rowid>=? order by rowid limit 1" % P, mid)
            if row and row[0][1] < since:
                low = row[0][0] + 1
            else:
                high = mid
        return low

    def items(self, thread, stamp):
        """How many things a thread did today; counted again only when it moved."""
        seen = self.counts.get(thread)
        if stamp is None or seen is None or seen[0] != stamp:
            n = self.rows("select count(*) from %sturn_items where thread_id=? and rowid>=?" % P, thread, self.first)[0][0]
            self.counts[thread] = seen = (stamp, n)
        return seen[1]

    def act(self, thread):
        for kind, in self.rows("select type from %sturn_items where thread_id=? order by ordinal desc limit 8" % P, thread):
            if kind in ACTS:
                return ACTS[kind]
        return "magic"

    def collect(self, now):
        start = day_start(now)
        if start != self.day:
            self.day, self.counts = start, {}
            self.first = self.first_item(iso(start))
        today = iso(start)
        runs = dict(self.rows("select thread_id, status from %sruns where status in %s" % (P, LIVE)))
        asks = dict(self.rows("select thread_id, kind from %sruntime_requests where resolved_at is null and status not in %s" % (P, SHUT)))
        native = {c: t for c, t in self.rows(
            "select child_thread_id, thread_id from %ssubagents where status in ('pending','running') and child_thread_id is not null" % P)}
        tasks = {}
        for tid, raw in self.rows(
                "select p.thread_id, p.payload_json from %sprovider_threads p join %sthreads t on t.thread_id=p.thread_id "
                "where (case when json_valid(p.payload_json) then json_array_length(p.payload_json,'$.pendingBackgroundTasks')>0 else 0 end) "
                "and t.deleted_at is null and t.archived_at is null "
                "and json_extract(t.payload_json,'$.activeProviderThreadId')=p.provider_thread_id" % (P, P)):
            tasks[tid] = [str(t.get("description") or t.get("kind") or "command")[:120]
                          for t in json.loads(raw)["pendingBackgroundTasks"]]
        known = set(runs) | set(asks) | set(native) | set(native.values()) | set(tasks)
        marks = ",".join("?" * len(known))
        watched = ("exists (select 1 from json_each(coalesce(json_extract(payload_json,'$.pullRequests'),'[]')) "
                   "where json_extract(value,'$.watch') is not null)")
        found = self.db.execute(
            "select thread_id, project_id, title, updated_at, payload_json from %sthreads where deleted_at is null and "
            "archived_at is null and (updated_at>=? or thread_id in (%s) or (json_type(payload_json,'$.pullRequests[0]') "
            "is not null and %s))" % (P, marks, watched), [today, *known]).fetchall()
        # A helper counts for the session that started it, however deep it sits.
        roots, kids, items = {}, {}, {}
        for tid, pid, title, stamp, raw in found:
            p = json.loads(raw)
            line = p.get("lineage") or {}
            live = tid in runs or tid in native
            n = self.items(tid, None if live else stamp)
            items[pid] = items.get(pid, 0) + n
            row = dict(id=tid, project=pid, title=title or "Untitled", n=n, p=p, stamp=stamp,
                       model=(p.get("modelSelection") or {}).get("model") or "")
            if line.get("relationshipToParent") == "subagent":
                if live or tid in asks:
                    kids.setdefault(line.get("rootThreadId") or line.get("parentThreadId"), []).append(row)
            else:
                roots[tid] = row
        out = []
        for tid, t in roots.items():
            p, mine = t["p"], kids.get(tid, [])
            watch = [r for r in p.get("pullRequests") or [] if r.get("watch")]
            last = self.rows("select status, completed_at from %sruns where thread_id=? and status!='queued' order by ordinal desc limit 1" % P, tid)
            status, ended = last[0] if last else ("idle", None)
            if tid in asks or any(k["id"] in asks for k in mine):
                state = "needs"
            elif tid in runs and not (runs[tid] == "waiting" and (mine or tasks.get(tid))):
                state = "working"
            elif mine or tid in runs or tasks.get(tid):
                state = "waiting"
            elif watch:
                state = "watching"
            elif status == "failed":
                state = "failed"
            else:
                state = "resting"
            settled = p.get("settledOverride") == "settled" or bool(p.get("settledAt"))
            if state in ("resting", "failed") and (p.get("snoozedUntil") or "") > iso(now):
                state = "resting"
                settled = True
            out.append(dict(
                id=tid, project=t["project"], title=t["title"], model=t["model"], state=state, items=t["n"],
                act=self.act(tid) if state == "working" else "", settled=settled,
                unread=bool(state == "resting" and not settled and ended and ended > (p.get("lastVisitedAt") or "")),
                since=ended or t["stamp"],
                tasks=tasks.get(tid, []),
                prs=[dict(number=r.get("number"), url=r.get("url") or "", checks=(r.get("snapshot") or {}).get("checksState") or "",
                          watch=bool(r.get("watch"))) for r in p.get("pullRequests") or []
                     if r.get("watch") or (r.get("snapshot") or {}).get("state") == "open"][:6],
                issues=[dict(key=i.get("displayKey") or i.get("key") or "", title=i.get("title") or "", url=i.get("url") or "")
                        for i in p.get("issues") or []][:4],
                helpers=[dict(id=k["id"], title=k["title"], model=k["model"], items=k["n"], act=self.act(k["id"]),
                              needs=k["id"] in asks) for k in sorted(mine, key=lambda k: k["id"])]))
        wanted = {t["project"] for t in roots.values()} | set(items)
        names = {i: dict(title=n or os.path.basename(w or ""), items=items.get(i, 0)) for i, n, w in self.rows(
            "select project_id, title, workspace_root from projection_projects") if i in wanted}
        out.sort(key=lambda t: t["id"])
        return dict(projects=names, threads=out)


def env_id():
    try:
        with open(os.path.join(HOME, "environment-id")) as f:
            return f.read().strip()
    except OSError:
        return ""


def main():
    say = lambda data: print(json.dumps(data, separators=(",", ":")), flush=True)
    head = dict(v=1, host=socket.gethostname(), env=env_id())
    if not os.path.exists(DB):
        say(dict(head, error="T3 Code has no sessions on this machine"))
        return
    box, seen, sent, beat, day = Collector(), None, None, 0.0, None
    while True:
        now = time.time()
        try:
            version = box.rows("pragma data_version")[0][0]
            # A snoozed session wakes and a day ends without a write, so look again each minute.
            if (version, int(now // 60)) != seen:
                data = box.collect(now)
                seen = (version, int(now // 60))
                if data != sent:
                    sent, beat = data, now
                    say(dict(head, ts=int(now), **data))
        except sqlite3.OperationalError as e:
            if "locked" not in str(e) and "busy" not in str(e):
                say(dict(head, error="T3 Code's database changed: %s" % e))
                return
        if ONCE:
            return
        if now - beat >= BEAT:
            beat = now
            say(dict(v=1, beat=int(now)))
        time.sleep(POLL)


if __name__ == "__main__":
    try:
        main()
    except (BrokenPipeError, KeyboardInterrupt):
        os._exit(0)
