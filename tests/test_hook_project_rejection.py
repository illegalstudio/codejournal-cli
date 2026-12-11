import subprocess
from auto_sync_support import Handler
from hook_outbox_support import HookOutboxCase

BLOCKED = "git.example.test/acme/blocked"


class HookProjectRejectionTest(HookOutboxCase):
    def checkout(self, name):
        path = self.base / name
        subprocess.run(["git", "init", "-q", str(path)], check=True)
        subprocess.run(["git", "-C", str(path), "remote", "add", "origin",
                        f"https://git.example.test/acme/{name}.git"], check=True)
        return str(path.resolve())

    def queue_mixed(self):
        Handler.rejected_remotes.add(BLOCKED)
        blocked = self.checkout("blocked")
        origin = self.origin()
        held = [self.save(origin, project_explicit=False, cwd=blocked)[0] for _ in range(2)]
        delivered = {self.save(origin, project_explicit=False, cwd=self.checkout("fine"))[1]["id"],
                     self.save(origin)[1]["id"]}
        return blocked, held, delivered

    def project_lookups(self):
        return Handler.resolve_calls

    def test_sync_delivers_other_events_and_names_the_rejected_checkout(self):
        blocked, held, delivered = self.queue_mixed()
        result = self.cli("sync", check=False)
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"2 hook event(s) stay queued because the server rejected the project of {blocked}",
                      result.stderr)
        self.assertIn("422", result.stderr)
        self.assertEqual(Handler.events_applied, delivered)
        self.assertEqual(sorted(self.folder.glob("*.json")), sorted(held))
        self.assertEqual(self.project_lookups().count(BLOCKED), 1)
        self.assertFalse(any(path.endswith("/projects") for _key, path, _body, _time in Handler.calls))

        Handler.rejected_remotes.clear()
        self.cli("sync")
        self.assertEqual(list(self.folder.glob("*.json")), [])
        self.assertEqual(len(Handler.events_applied), 4)

    def test_automatic_sync_records_the_rejection_after_delivering_the_rest(self):
        self.env.update(CODE_JOURNAL_AUTO_SYNC="on")
        blocked, held, delivered = self.queue_mixed()
        self.cli("projects")
        self.wait_for(lambda: self.saved().get("blocked"))
        self.assertIn(f"the project of {blocked}", self.saved()["last_error"])
        self.assertEqual(Handler.events_applied, delivered)
        self.assertEqual(sorted(self.folder.glob("*.json")), sorted(held))
