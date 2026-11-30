import json
from unittest.mock import patch
from feedback_audit_support import AuditCase, Handler
from pending_plan_server import Plans


def unavailable(handler):
    if "Content-Length" in handler.headers:
        handler.rfile.read(int(handler.headers["Content-Length"]))
    data = b"<html>502 Bad Gateway</html>"
    handler.send_response(502)
    handler.send_header("Content-Type", "text/html")
    handler.send_header("Content-Length", str(len(data)))
    handler.end_headers()
    handler.wfile.write(data)


class PlanCachedReadsTest(AuditCase):
    def setUp(self):
        super().setUp()
        self.plans = Plans()
        for method in ["do_POST", "do_PATCH"]:
            self.enterContext(patch.object(Handler, method, lambda handler: self.plans.write(handler)))
        self.enterContext(patch.object(Handler, "do_GET", lambda handler: self.plans.read(handler)))
        created = self.cli("--json", "--project", "fixture", "plan", "create", "--title", "Release", "--body", "First")
        self.assertEqual(created.returncode, 0, created.stderr)
        self.ident = json.loads(created.stdout)["plan"]["id"]
        self.assertEqual(self.cli("plan", "show", self.ident).returncode, 0)
        self.plans.items[self.ident].update(body="Second", revision=2)

    def test_a_cached_read_is_labelled_refused_with_fresh_and_guards_a_stale_body(self):
        with patch.object(Handler, "do_GET", unavailable):
            shown = self.cli("plan", "show", self.ident)
            fresh = self.cli("plan", "show", self.ident, "--fresh")
        self.assertEqual(shown.returncode, 0, shown.stderr)
        self.assertIn("cached:    copy saved at", shown.stdout)
        self.assertIn("revision:  1", shown.stdout)
        self.assertNotEqual(fresh.returncode, 0)
        self.assertIn("--fresh refuses the cached copy", fresh.stderr)
        stale = self.cli("plan", "update", self.ident[:8], "--base", "2", "--body", "First, edited")
        self.assertNotEqual(stale.returncode, 0)
        self.assertIn("cached copy of revision 1, older than --base 2", stale.stderr)
        self.assertEqual([method for _, method, _ in self.plans.attempts], ["POST"])
        appended = self.cli("plan", "update", self.ident, "--base", "2", "--title", "Release notes")
        self.assertEqual(appended.returncode, 0, appended.stderr)
        self.assertEqual(self.cli("plan", "show", self.ident).returncode, 0)
        current = self.cli("plan", "update", self.ident, "--base", "3", "--body", "Second, edited")
        self.assertEqual(current.returncode, 0, current.stderr)
        self.assertEqual(self.plans.items[self.ident]["body"], "Second, edited")

    def test_an_unreachable_server_shows_queued_edits_on_the_cached_plan(self):
        queued = self.cli("--offline", "plan", "update", self.ident, "--base", "1", "--title", "Queued title")
        self.assertEqual(queued.returncode, 0, queued.stderr)
        with patch.object(Handler, "do_GET", unavailable):
            shown = self.cli("--json", "plan", "show", self.ident)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        payload = json.loads(shown.stdout)
        self.assertTrue(payload["local_pending"])
        self.assertEqual((payload["plan"]["title"], payload["plan"]["revision"]), ("Queued title", 2))
        self.assertIn("HTTP 502", shown.stderr)
