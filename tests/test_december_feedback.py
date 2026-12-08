import json
import urllib.parse
from unittest.mock import patch
from feedback_audit_support import AuditCase, Handler, RESOURCE

LOG = {"id": RESOURCE, "project_slug": "fixture", "status": "done", "created_at": "2026-12-01 09:00:00+00",
       "agent": "codex", "title": "Synthetic log title", "body": "Synthetic log body", "refs": []}
ENTRY = {"id": RESOURCE, "project_slug": "fixture", "kind": "gotcha", "status": "active",
         "created_at": "2026-12-01 09:00:00+00", "title": "Synthetic entry title", "body": "Synthetic entry body",
         "scope": "project", "topics": [], "refs": [], "usage": {}}
DOCS = [{"id": RESOURCE, "title": "Long synthetic guide", "match_excerpt": "a table row that mentions length"}]


def answer(routes):
    """A GET handler answering the first route whose fragment the path contains."""
    def handler(self):
        path = urllib.parse.urlparse(self.path).path
        Handler.calls.append(("GET", self.path, None))
        for fragment, status, value in routes:
            if fragment in path:
                return self.reply(status, value)
        self.reply(200, {"project": {"slug": "fixture"}, "entries": []})
    return handler


class DecemberFeedbackTest(AuditCase):
    def setUp(self):
        super().setUp()
        self.env['CODE_JOURNAL_AUTO_SYNC'] = 'off'

    def patched(self, extra):
        def handler(handler_self):
            body = json.loads(handler_self.rfile.read(int(handler_self.headers["Content-Length"])))
            Handler.calls.append(("PATCH", handler_self.path, body))
            handler_self.reply(200, {"doc": {"id": RESOURCE, "revision": 3},
                                     "log": {"id": RESOURCE, "revision": 2, **extra}, **extra})
        return handler

    def last_body(self):
        return Handler.calls[-1][2]

    def test_remove_ref_edits_a_full_list_in_one_update(self):
        with patch.object(Handler, 'do_PATCH', self.patched({"refs_before": 30, "refs_after": 29})):
            doc = self.cli('doc', 'update', 'aaaaaaaa', '--add-ref', 'path:src/new.rs',
                           '--remove-ref', 'path:src/a.rs', '--remove-ref', 'path:src/b.rs')
            self.assertEqual(doc.returncode, 0, doc.stderr)
            self.assertEqual(self.last_body()['remove_refs'], [{"kind": "path", "value": "src/a.rs"},
                                                               {"kind": "path", "value": "src/b.rs"}])
            self.assertEqual(self.last_body()['add_refs'], [{"kind": "path", "value": "src/new.rs"}])
            self.assertIn('Refs: 30 before, 29 now.', doc.stdout)
            log = self.cli('log', 'update', 'aaaaaaaa', '--remove-ref', 'commit:abcdef12')
            self.assertEqual(log.returncode, 0, log.stderr)
            self.assertEqual(self.last_body(), {"remove_refs": [{"kind": "commit", "value": "abcdef12"}]})
        calls = len(Handler.calls)
        both = self.cli('plan', 'update', 'aaaaaaaa', '--ref', 'path:a', '--remove-ref', 'path:b')
        self.assertNotEqual(both.returncode, 0)
        invalid = self.cli('doc', 'update', 'aaaaaaaa', '--remove-ref', 'src/a.rs:5')
        self.assertIn('invalid ref', invalid.stderr)
        self.assertEqual(len(Handler.calls), calls)
        with patch.object(Handler, 'do_PATCH', self.patched({})):
            for command in (['doc', 'update', 'aaaaaaaa'], ['log', 'update', 'aaaaaaaa']):
                ignored = self.cli(*command, '--remove-ref', 'path:src/a.rs')
                self.assertNotEqual(ignored.returncode, 0)
                self.assertIn('does not support --add-ref or --remove-ref', ignored.stderr)

    def test_show_with_the_short_id_of_a_log_shows_the_log(self):
        routes = [("/entries/", 422, {"message": "Entry ID is missing or ambiguous"}),
                  ("/records/", 200, {"matches": [{"id": RESOURCE, "type": "log", "title": LOG["title"],
                                                   "command": f"cj log show {RESOURCE}"}]}),
                  ("/logs/", 200, {"log": LOG})]
        with patch.object(Handler, 'do_GET', answer(routes)):
            shown = self.cli('show', 'aaaaaaaa')
        self.assertEqual(shown.returncode, 0, shown.stderr)
        self.assertIn('Synthetic log body', shown.stdout)
        self.assertIn('aaaaaaaa identifies a log, not a knowledge entry', shown.stderr)
        watch = [("/entries/", 422, {"message": "Entry ID is missing or ambiguous"}),
                 ("/records/", 200, {"matches": [{"id": RESOURCE, "type": "watch", "title": "W",
                                                  "command": f"cj watch output {RESOURCE}"}]})]
        with patch.object(Handler, 'do_GET', answer(watch)):
            refused = self.cli('show', 'aaaaaaaa')
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn(f'read it with cj watch output {RESOURCE}', refused.stderr)

    def test_entry_show_labels_the_title(self):
        with patch.object(Handler, 'do_GET', answer([("/entries/", 200, {"entry": ENTRY})])):
            shown = self.cli('entry', 'show', 'aaaaaaaa', '--no-track')
        self.assertEqual(shown.returncode, 0, shown.stderr)
        lines = shown.stdout.splitlines()
        self.assertEqual(lines[1], 'title:     Synthetic entry title')
        self.assertEqual(lines.count('Synthetic entry title'), 0)
        self.assertEqual(lines[-1], 'Synthetic entry body')

    def test_related_documents_are_listed_by_title_unless_excerpts_are_asked(self):
        with patch.object(Handler, 'do_GET', answer([("/entries", 200, {"entries": [], "documents": DOCS})])):
            short = self.cli('search', 'fgets length', '--all-projects')
            verbose = self.cli('search', 'fgets length', '--all-projects', '--verbose')
            phrase = self.cli('search', 'fgets length', '--all-projects', '--literal')
        self.assertEqual(short.returncode, 0, short.stderr)
        self.assertIn('aaaaaaaa  Long synthetic guide', short.stdout)
        self.assertNotIn('a table row', short.stdout)
        self.assertIn('add --verbose for matching excerpts', short.stdout)
        self.assertIn('match: a table row that mentions length', verbose.stdout)
        self.assertIn('match: a table row that mentions length', phrase.stdout)

    def test_the_last_line_of_an_argument_error_names_the_problem(self):
        cases = [
            (['add', '--kind', 'gotcha', '--title', 'T', '--body', 'B', '--topics', 'x', '--topic', 'y'],
             'error: cj add has no argument --topic (did you mean --topics?); nothing ran; see cj add --help'),
            (['task', 'add', '--title', 'T', '--topic', 'x'],
             'error: cj task add has no argument --topic; nothing ran; see cj task add --help'),
            (['add', '--kind', 'gotcha', '--title', 'T', 'The text'],
             'error: cj add takes no positional text and recorded nothing; pass the text with --body "..." or --body-file FILE'),
        ]
        for args, last in cases:
            result = self.cli(*args)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertEqual(result.stderr.strip().splitlines()[-1], last)
        self.assertEqual([call for call in Handler.calls if call[0] != 'GET'], [])
