import json
import unittest
import urllib.parse
from unittest.mock import patch
from feedback_audit_support import AuditCase, Handler

LOG = "5168ed64-0000-4000-8000-000000000001"
SUMMARY = {"id": LOG, "title": "Canceled the release", "status": "done", "created_at": "2026-11-27 10:00:00+00"}
FULL = dict(SUMMARY, project_slug="fixture", agent="claude", refs=[],
            body="Canceled because the payment page still pointed at the sandbox.")


def brief_with_logs(handler):
    body = json.loads(handler.rfile.read(int(handler.headers["Content-Length"])))
    Handler.calls.append(("POST", handler.path, body))
    handler.reply(200, {"project": {"slug": "fixture"}, "rules": "", "logs": [SUMMARY]})


def log_list(handler):
    Handler.calls.append(("GET", handler.path, None))
    path = urllib.parse.urlparse(handler.path).path
    if path.endswith("/projects/fixture/logs"):
        return handler.reply(200, {"logs": [FULL]})
    handler.reply(404, {"message": "Not found"})


class LogOfflineTest(AuditCase):
    def test_a_log_listed_in_the_brief_stays_readable_offline(self):
        with patch.object(Handler, "do_POST", brief_with_logs), patch.object(Handler, "do_GET", log_list):
            self.assertEqual(self.cli("--project", "fixture", "brief").returncode, 0)
            self.assertEqual(self.cli("--project", "fixture", "brief").returncode, 0)
        lists = [call for call in Handler.calls if call[0] == "GET" and "/logs" in call[1]]
        self.assertEqual(len(lists), 1)
        result = self.cli("--json", "--offline", "--project", "fixture", "log", "show", LOG[:8])
        self.assertEqual(result.returncode, 0, result.stderr)
        shown = json.loads(result.stdout)
        self.assertTrue(shown["cached"])
        self.assertEqual(shown["log"]["body"], FULL["body"])
        self.assertIn("kept from a recent brief", result.stderr)
        unknown = self.cli("--offline", "--project", "fixture", "log", "show", "ffffffff")
        self.assertNotEqual(unknown.returncode, 0)


if __name__ == "__main__":
    unittest.main()
