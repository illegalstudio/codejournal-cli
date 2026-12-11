import http.server
import json
import os
import pathlib
import subprocess
import tempfile
import threading
import unittest
import urllib.parse


ROOT = pathlib.Path(__file__).resolve().parents[1]
REMOTE = "git.example.test/acme/repo"
PROJECT = {"id": "11111111-1111-4111-8111-111111111111", "slug": "repo", "name": "Repo",
           "remote_url": REMOTE, "archived_at": None}


class Handler(http.server.BaseHTTPRequestHandler):
    calls = []
    registered = False
    paused_at = None
    failing = False

    def log_message(self, *_args):
        pass

    def reply(self, status, value):
        data = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def project(self):
        return dict(PROJECT, paused_at=Handler.paused_at)

    def brief(self):
        if Handler.paused_at:
            return {"error": "Project is paused", "code": "project_paused", "paused": True,
                    "project": self.project(), "notices": ["Code Journal is paused for this project."]}
        return {"project": self.project(), "counts": {}, "rules": "Repository rule"}

    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        self.calls.append(("GET", url.path, None))
        if Handler.failing:
            return self.reply(503, {"message": "Unavailable"})
        if url.path.endswith("/projects/resolve"):
            remote = urllib.parse.parse_qs(url.query).get("remote_url", [""])[0]
            if Handler.registered and remote == REMOTE:
                return self.reply(200, {"project": {"id": PROJECT["id"], "slug": "repo"}})
            return self.reply(404, {"message": "Project not found"})
        if not Handler.registered:
            return self.reply(404, {"message": "Project not found"})
        if url.path.endswith("/brief"):
            return self.reply(200, self.brief())
        if url.path.endswith("/projects"):
            return self.reply(200, {"projects": [self.project()]})
        self.reply(200, {"project": dict(self.project(), counts={}, paths=[])})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.calls.append(("POST", self.path, body))
        if self.path.endswith("/projects"):
            Handler.registered = True
            return self.reply(201, {"project": {"slug": "repo"}})
        if self.path.endswith("/projects/repo/pause"):
            Handler.paused_at = "2026-12-11T10:00:00Z" if body["paused"] else None
            return self.reply(200, {"project": self.project()})
        if self.path.endswith("/brief"):
            return self.reply(200, self.brief())
        self.reply(201, {"ok": True})


class ProjectActivationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True, capture_output=True)
        cls.binary = str(ROOT / "target" / "debug" / "cj")
        cls.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self):
        Handler.calls.clear()
        Handler.registered = False
        Handler.paused_at = None
        Handler.failing = False
        temp = tempfile.TemporaryDirectory(prefix="cj-activation-")
        self.addCleanup(temp.cleanup)
        self.base = pathlib.Path(os.path.realpath(temp.name))
        self.repo = self.base / "repo"
        subprocess.run(["git", "init", "-q", str(self.repo)], check=True)
        subprocess.run(["git", "-C", str(self.repo), "remote", "add", "origin",
                        f"https://{REMOTE}.git"], check=True)
        config = self.base / "config" / "codejournal"
        config.mkdir(parents=True)
        (config / "config.json").write_text(json.dumps({
            "server": f"http://127.0.0.1:{self.server.server_port}", "tenant": "demo"}))
        self.env = {key: value for key, value in os.environ.items() if key != "CJ_PROJECT"}
        self.env.update(XDG_CONFIG_HOME=str(self.base / "config"), XDG_STATE_HOME=str(self.base / "state"),
                        XDG_CACHE_HOME=str(self.base / "cache"), CJ_TOKEN="test-token",
                        CODE_JOURNAL_HOOK_FLUSH="off", CODE_JOURNAL_AUTO_SYNC="off",
                        CLAUDE_CODE_SESSION_ID="session-one", GIT_CEILING_DIRECTORIES=str(self.base))
        self.payload = {"session_id": "session-one", "cwd": str(self.repo)}

    def cli(self, *args, payload=None):
        return subprocess.run([self.binary, *args], cwd=self.repo, env=self.env, text=True,
                              input=json.dumps(payload) if payload else None,
                              capture_output=True, timeout=10)

    def session_start(self):
        result = self.cli("hook", "SessionStart", payload=self.payload)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def edit(self):
        self.cli("hook", "PostToolUse", payload={**self.payload, "tool_name": "Write",
                                                 "tool_input": {"file_path": "draft.txt"}})

    def queued(self):
        return list((self.base / "state/codejournal/outbox").glob("*.json"))

    def posts(self):
        return [(path, body) for method, path, body in Handler.calls if method == "POST"]

    def declines(self):
        return list((self.base / "state/codejournal/declined").glob("*"))

    def test_new_repository_session_offers_activation_and_records_nothing(self):
        output = self.session_start()
        self.assertFalse(output["journal_active"])
        context = output["hookSpecificOutput"]["additionalContext"]
        self.assertIn("Ask the user once", context)
        self.assertIn("cj project activate", context)
        self.assertIn("cj project deactivate", context)
        self.edit()
        self.assertEqual(self.cli("hook", "Stop", payload=self.payload).stdout, "")
        self.assertEqual(self.queued(), [])
        self.assertEqual(self.posts(), [])

    def test_declining_a_new_repository_stays_on_this_machine(self):
        result = self.cli("project", "deactivate")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Nothing was sent to the server", result.stdout)
        self.assertEqual(self.posts(), [])
        markers = self.declines()
        self.assertEqual(len(markers), 1)
        self.assertNotIn("repo", markers[0].name)
        context = self.session_start()["hookSpecificOutput"]["additionalContext"]
        self.assertIn("turned off for this repository on this machine", context)
        self.assertNotIn("Ask the user", context)
        self.assertIn("turned off for this repository", self.cli("brief").stdout)
        refused = self.cli("add", "--kind", "gotcha", "--title", "x", "--body", "y")
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("turned off for this repository", refused.stderr)
        self.assertEqual(self.posts(), [])

    def test_a_local_decline_holds_while_the_server_is_unreachable(self):
        self.assertEqual(self.cli("project", "deactivate").returncode, 0)
        Handler.failing = True
        output = self.session_start()
        self.assertFalse(output["journal_active"])
        self.assertIn("turned off for this repository", output["hookSpecificOutput"]["additionalContext"])
        self.edit()
        self.assertEqual(self.queued(), [])

    def test_activation_creates_the_project_clears_the_decline_and_enables_the_session(self):
        self.session_start()
        self.assertEqual(self.cli("project", "deactivate").returncode, 0)
        result = self.cli("project", "activate")
        self.assertEqual(result.returncode, 0, result.stderr)
        created = [body for path, body in self.posts() if path.endswith("/projects")]
        self.assertEqual(len(created), 1)
        self.assertEqual(created[0]["remote_url"], REMOTE)
        self.assertEqual(self.declines(), [])
        self.edit()
        self.assertEqual(len(self.queued()), 1)
        self.assertIn("Repository rule", self.cli("brief").stdout)

    def test_existing_project_pauses_and_resumes_with_its_history(self):
        Handler.registered = True
        result = self.cli("project", "deactivate")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Paused Code Journal for project repo", result.stdout)
        self.assertEqual(self.posts(), [("/api/v1/tenants/demo/projects/repo/pause", {"paused": True})])
        self.assertEqual(self.declines(), [])
        self.assertIn("Paused: Code Journal records nothing", self.cli("brief").stdout)
        output = self.session_start()
        self.assertFalse(output["journal_active"])
        self.assertIn("cj project activate", output["hookSpecificOutput"]["additionalContext"])
        self.edit()
        self.assertEqual(self.queued(), [])
        self.assertIn("(paused, records nothing)", self.cli("projects").stdout)
        resumed = self.cli("project", "activate")
        self.assertEqual(resumed.returncode, 0, resumed.stderr)
        self.assertEqual(self.posts()[-1], ("/api/v1/tenants/demo/projects/repo/pause", {"paused": False}))
        self.assertIn("Repository rule", self.cli("brief").stdout)


if __name__ == "__main__":
    unittest.main()
