import unittest
from unittest.mock import patch
from auto_sync_support import AutoSyncCase, Handler


def router_page(self):
    """What a local router or proxy answers while the application behind it is down."""
    if "Content-Length" in self.headers:
        self.rfile.read(int(self.headers["Content-Length"]))
    Handler.calls.append((self.headers.get("Idempotency-Key"), self.path, None, 0))
    data = b"<html><body>404 page not found</body></html>"
    self.send_response(404)
    self.send_header("Content-Type", "text/html")
    self.send_header("Content-Length", str(len(data)))
    self.end_headers()
    self.wfile.write(data)


class OutboxOutageTest(AutoSyncCase):
    def test_a_router_page_is_an_outage_for_writes_and_reads(self):
        self.cli("projects")
        with patch.object(Handler, "do_POST", router_page):
            self.env["CODE_JOURNAL_AUTO_SYNC"] = "off"
            queued = self.cli("add", "--kind", "discovery", "--title", "During outage", "--body", "Synthetic")
            self.assertTrue(queued["queued"])
            self.env["CODE_JOURNAL_AUTO_SYNC"] = "on"
            self.cli("projects")
            self.wait_for(lambda: self.saved().get("next_retry_at") and self.saved().get("last_error"))
            self.assertFalse(self.saved()["blocked"])
            self.assertIn("did not come from the Code Journal API", self.saved()["last_error"])
            self.assertNotIn("set_aside", self.queue()[0].read_text())
            with patch.object(Handler, "do_GET", router_page):
                cached = self.cli("projects", check=False)
            self.assertEqual(cached.returncode, 0)
            self.assertIn("did not come from the Code Journal API", cached.stderr)
            self.assertIn("using a response cached", cached.stderr)
        self.wait_for(lambda: not self.queue())
        self.assertEqual([body["title"] for _, body in Handler.applied], ["During outage"])


if __name__ == "__main__":
    unittest.main()
