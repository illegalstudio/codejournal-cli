import json
import unittest
from unittest.mock import patch
from auto_sync_support import AutoSyncCase, Handler

TASK = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
STALE = "a" * 64
CURRENT = "b" * 64


def patch_task(self):
    body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
    Handler.calls.append((self.headers.get("Idempotency-Key"), self.path, body, 0))
    if body.get("based_on") == STALE:
        return self.respond(409, {"message": "Task changed; read it again"})
    self.respond(200, {"task": {"id": TASK, "body_version": "next"}})


class OutboxBlockageTest(AutoSyncCase):
    def edit(self, *content, base=STALE):
        return self.cli("--offline", "task", "edit", TASK[:8], "--base", base, *content)

    def marked(self, request_id):
        return any(json.loads(path.read_text()).get("set_aside") for path in self.queue()
                   if json.loads(path.read_text())["id"] == request_id)

    def test_a_rejected_edit_is_set_aside_while_other_writes_go_and_its_record_waits(self):
        with patch.object(Handler, "do_PATCH", patch_task, create=True):
            first = self.edit("--append-body", "Synthetic context")
            self.cli("projects")
            self.wait_for(lambda: self.marked(first["id"]))
            independent = self.cli("add", "--kind", "discovery", "--title", "Later", "--body", "Synthetic")
            self.assertFalse(independent["queued"])
            self.assertEqual([body["title"] for _, body in Handler.applied], ["Later"])
            same = self.edit("--append-body", "More context", base=CURRENT)
            behind = same["queued_behind"]
            self.assertEqual((behind["request_id"], behind["ahead"], behind["rejected"], behind["set_aside"]),
                             (first["id"], 1, True, True))
            self.assertIn("Task changed", behind["error"])
            for part in ["same record as an earlier queued write the server rejected",
                         f"cj outbox rebase {first['id'][:8]} --base VERSION", f"cj outbox drop {first['id'][:8]}"]:
                self.assertIn(part, same["next"])
            aside = self.cli("status")["automatic_sync"]["set_aside"]
            self.assertEqual([(item["request_id"], item["waiting"]) for item in aside], [(first["id"], 1)])
            failed = self.cli("sync", check=False)
            self.assertNotEqual(failed.returncode, 0)
            for part in ["1 queued write(s) were set aside", "1 later write(s) to the same records wait",
                         f"write {first['id'][:8]}", "Task changed"]:
                self.assertIn(part, failed.stderr)
            names = [path.name for path in self.queue()]
            result = self.cli("outbox", "rebase", first["id"][:8], "--base", CURRENT)
            self.assertEqual((result["rebased"], result["field"], result["from"], result["to"],
                              result["replaces_body"], result["sent"]),
                             (first["id"], "based_on", STALE, CURRENT, False, False))
            self.assertEqual([path.name for path in self.queue()], names)
            self.assertFalse(self.marked(first["id"]))
            self.cli("sync")
            self.assertEqual(self.queue(), [])
            delivered = [call[2] for call in Handler.calls if call[1].endswith(TASK[:8])]
            self.assertEqual([(body["based_on"], body["append_body"]) for body in delivered[-2:]],
                             [(CURRENT, "Synthetic context"), (CURRENT, "More context")])
            self.assertNotIn("set_aside", self.cli("status")["automatic_sync"])

    def test_rebase_refuses_writes_without_a_base_and_warns_about_replacements(self):
        plain = self.enqueue()
        refused = self.cli("outbox", "rebase", plain["id"], "--base", CURRENT, check=False)
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("carries no base revision", refused.stderr)
        replacing = self.edit("--body", "Synthetic replacement")
        before = {path.name: path.read_bytes() for path in self.queue()}
        same = self.cli("outbox", "rebase", replacing["id"], "--base", STALE, check=False)
        self.assertIn(f"already based on {STALE}", same.stderr)
        self.assertEqual({path.name: path.read_bytes() for path in self.queue()}, before)
        result = self.cli("outbox", "rebase", replacing["id"], "--base", CURRENT)
        self.assertTrue(result["replaces_body"])
        self.env["CODE_JOURNAL_AUTO_SYNC"] = "off"
        later = self.enqueue("Later")
        self.assertEqual((later["queued_behind"]["ahead"], later["queued_behind"]["rejected"]), (2, False))
        self.assertIn("Background delivery retries when online", later["next"])


if __name__ == "__main__":
    unittest.main()
