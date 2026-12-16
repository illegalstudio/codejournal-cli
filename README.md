<p align="center">
  <img src="assets/logo.png" alt="Code Journal logo" width="130">
</p>

<h1 align="center">Code Journal CLI</h1>

<p align="center">
  <em>Project memory, right where you work.</em>
</p>

<p align="center">
  <a href="https://github.com/illegalstudio/codejournal-cli/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/illegalstudio/codejournal-cli/ci.yml?branch=main&amp;style=flat-square&amp;label=tests&amp;color=2563EB" alt="Tests"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/CLI-Rust-2563EB?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Built with Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2563EB?style=flat-square" alt="MIT license"></a>
</p>

<p align="center">
  <strong>Knowledge and work history &middot; Agent integrations &middot; Offline queue &middot; Git context</strong>
</p>

<p align="center">
  The open-source <code>cj</code> client connects developers and AI coding agents to Code Journal.
  Capture discoveries, maintain plans and tasks, and carry useful context from one session to the next.
  The hosted service owns journal storage and business rules; this client handles terminal commands,
  local Git observations, agent hooks, durable delegations, and offline delivery.
</p>

<p align="center">
  <a href="https://codejournal.online"><strong>codejournal.online</strong></a>
</p>

---

## Install

### Homebrew

On macOS or Linux:

```bash
brew install illegalstudio/tap/codejournal-cli
cj --version
```

### mise

Install the published binary with mise:

```bash
mise use -g github:illegalstudio/codejournal-cli@0.1.8
cj --version
```

Use `@latest` to follow stable releases. mise waits 24 hours before selecting a newly published release with `latest`; an explicit version installs it immediately. See [mise release-age settings](https://mise.jdx.dev/configuration/settings.html#minimum_release_age).

### Direct download

Download an archive for your operating system and processor from [Releases](https://github.com/illegalstudio/codejournal-cli/releases), verify it against the release's `SHA256SUMS`, and put `cj` on your `PATH`.

For a user-local installation on macOS or Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/illegalstudio/codejournal-cli/main/install.sh | sh
```

The installer verifies the published checksum before installing into `~/.local/bin`. Add that directory to your `PATH`. Set `CJ_VERSION=0.1.8` to choose a release or `CJ_INSTALL_DIR` to choose the installation directory.

On Windows, download the ZIP archive or use Scoop:

```powershell
scoop install https://github.com/illegalstudio/codejournal-cli/releases/latest/download/codejournal-cli.json
```

## Connect your account

Create and verify an account at https://codejournal.online, then connect the CLI:

```bash
cj login
cj whoami
cj setup agents --dry-run
cj setup agents
```

Login opens the approval page in your browser and prints its address and a code: type the code there, check where the request came from, and choose the workspace. If you open the address yourself, type or paste it into a new browser tab; a link clicked inside another app, such as an agent's chat, can open a restricted tab that cannot sign in. The CLI saves the selected service and workspace. Tokens use the system keyring where available, with a user-only file fallback. `cj logout` revokes the device token.

Configuration and local state live in the platform's folders: `~/.config/codejournal` and `~/.local/state/codejournal` on Linux, `~/Library/Application Support/com.illegalstudio.codejournal` on macOS. An absolute `XDG_CONFIG_HOME` or `XDG_STATE_HOME` moves them to its `codejournal` folder on every platform; on macOS an existing login in Application Support stays in use until that XDG folder holds a configuration.
`cj login` connects to https://codejournal.online unless this machine has already saved another service. To use a different Code Journal service, pass its URL once with `cj --server URL login`; later commands reuse the saved service.

Code Journal supports Codex, Claude Code, Cursor, Grok, Kimi Code, Pi, and [OpenCode](#opencode).

`cj setup agents` manages all seven agents. It installs the embedded [Code Journal skill](skill/SKILL.md), preserves unrelated settings, and backs up settings it changes. Review and trust newly installed Codex hooks with `/hooks`. Grok, Kimi Code, and Pi receive a managed instruction block that loads the skill; setup preserves the rest of your instructions. OpenCode receives a native plugin and reuses a discoverable skill when available.

Codex rules automatically approve journal reads and `cj add --body ...` or `cj notify --body ...` with explicit inline content. Commands that read body files or change local notification delivery settings use ordinary Codex command review. Refresh the managed setup to replace an older broad rule.

To select an agent or remove the managed integration:

```bash
cj setup agents --agent kimi
cj setup agents --agent kimi --uninstall
```

Watch workers execute only a command authorized by a local `cj watch start`. The private authorization records the original command, directory, timeout and account scope, and can be consumed once. Changing the remote watch definition prevents execution.

### OpenCode

Install the skill and native plugin, then restart OpenCode:

```bash
cj setup agents --agent opencode --dry-run
cj setup agents --agent opencode
cj setup agents --agent opencode --status
```

Setup uses `~/.config/opencode`, respecting `XDG_CONFIG_HOME` and `OPENCODE_CONFIG_DIR`. It reuses a skill discovered in the standard global OpenCode, Claude-compatible or shared-agent directories. Otherwise it installs `skills/code-journal/SKILL.md` in the OpenCode config directory. Shared skills are never overwritten or removed by the OpenCode target. Conflicting copies stop installation with their paths; identical existing copies are reported without adding another. Project-local skills and custom `skills.paths` remain user-managed.

The plugin loads the brief on startup/resume and after compaction, tracks tool activity and commit attribution, warns before concurrent edits, and records waiting and idle events. It reminds the agent to log changes through tool results and shows an idle reminder when needed. It does not automatically start another model turn. Session deletion records session end; closing the app has no equivalent OpenCode session-end event. Prompts, file contents and tool output are not sent to the journal.

```bash
cj setup agents --agent opencode --refresh
cj hooks status --agent opencode
cj setup agents --agent opencode --uninstall
```

`cj hooks install` and `cj hooks uninstall` also accept `--agent opencode` to manage only the plugin. Refresh updates CJ-owned files; customized files are preserved and reported. Keep `cj` authenticated and on your PATH. The integration was validated with OpenCode 1.18.31. OpenCode's `--pure` mode disables external plugins; `CODE_JOURNAL_HOOKS=off` disables CJ hook activity. Native [skill permissions](https://opencode.ai/docs/skills/) and existing tool permissions still apply.

## Delegate to another agent

The delegation broker, supervisor, provider adapters and MCP server are built into `cj`. Install and authenticate the provider CLI you want to use: Claude Code (`claude`), Codex (`codex`), Cursor (`agent` or `cursor-agent`), Grok (`grok`), Kimi Code (`kimi`) or Pi (`pi`). Delegation uses that provider's account and subscription. It does not require Python or any separate broker installation.

```sh
cj delegation start codex --cwd "$PWD" --mode read-only --prompt 'Review the login flow and report findings'
cj delegation wait ID --timeout 30
cj delegation answer ID --reply-to SEQ --body 'Use the documented behavior'
cj delegation result ID --timeout 30
cj delegation status ID
```

Use a full session UUID or a unique prefix of at least eight hex characters. Add `--id-only` to start when only the ID is needed. Default output omits full task text and diagnostic tails; `--full` requests complete content, keeping the last 2000 characters of each process tail. Bare waits remember delivered events separately from acknowledgement. `wait --until question|result|terminal` selects the wake condition; `result` waits through interim progress and returns a single top-level result; `--result-only` prints just `id`, `status`, `timed_out`, `result` and `error`. Timeouts can be up to 86400 seconds and never cancel the guest. Inspect `timed_out` and status before claiming completion.

`cj delegation output ID --lines 40 --max-chars 8000` shows a bounded, redacted readable diagnostic tail. Summary lines are timestamped in UTC and skip standalone stream markers, and `latest_event` reports the newest summarized tool, command or status with its time. Captures keep recent output after reaching their rolling limit; `--raw` opts into raw provider text. Full and compact JSON share top-level `id`, `status` and `progress`; `sync --full --events-only` avoids repeating task bodies. `list` is machine-wide; pass `--cwd PATH` to scope it to a checkout. Long reviews may need a larger inactivity budget, for example `start ... --stall-timeout 3600`. Recovery can set a new budget with `recover ID --stall-timeout 3600` while retaining prior failure evidence.

The default task mode is read-only. CJ attempts filesystem isolation for the provider and its shell commands: a working system Bubblewrap on Linux, then the copy embedded in Linux release binaries; macOS uses `sandbox-exec`. If sandbox preparation, permissions or startup fail, CJ automatically proceeds without sandbox. A warning and the `sandbox` report in start/status/sync/result explain whether isolation is actually enforced and why it is unavailable. Read-only instructions still apply without OS enforcement. A provider that already started is never rerun automatically after its own failure. Authorized scratch probes use `TMPDIR`. Linux archives include the bundled helper licenses and complete component sources under `third-party/`. Durable starts preserve messages and checkpoints across CLI exits. A guest completes only by publishing an explicit result; stdout alone is diagnostic. `recover ID` keeps the session history and fences older attempts; `cancel ID` stops the confirmed owned run. Live guests block duplicate recovery. Completed, failed or cancelled sessions require a new `start`. Attach immutable review evidence with `--context-file PATH` or a prior terminal result with `--context-result ID`; the guest reads snapshot hashes and ranges through `delegation context`. Guests run without your GitHub credentials, so `gh` fails inside the sandbox: attach each pull request or issue the guest must read with `--context-github REF` (a URL, `owner/repo#N`, or `#N` for this repository). The host's `gh` captures its description, comments, reviews and, for a pull request, the diff as an immutable `github-N` attachment. When GitHub refuses the diff, for example above its 20000-line limit, the attachment keeps the rest and tells the guest to read the changes from the checkout. Managed Claude, Grok and supported journal tool hooks surface pending host corrections at tool boundaries; other providers continue explicit polling.

Temporary local database contention is retried without rerunning the task; a busy supervisor keeps its guest alive. If a previous version left a session stalled, `recover ID` restarts that session after its recorded processes have exited.

Readable output decodes bounded nested text events and shows compact tool names, commands and paths. Reasoning and numeric byte arrays are omitted from summaries. Mise launchers are resolved to already-installed provider and interpreter paths before isolation. Missing installed targets produce guidance; CJ does not install or update provider packages. Dry runs do not execute mise.

Claude and Grok delegations stream tool activity and partial responses to keep long reviews observable. Provider output counts as activity; supervisor heartbeats alone do not. A silent guest still reaches its `--stall-timeout`, and completion still requires an explicit result.

`--mode write` requires a clean Git checkout and retains its writer lock through host review, a host commit and `cj delegation integrate ID`. The guest must publish a diff checkpoint and receive host approval before finishing. Before any result, it must read and acknowledge pending host corrections. It cannot commit or push. Use `cj delegation models TARGET` to inspect model options, and `run TARGET --dry-run --prompt TEXT` to inspect arguments without launching a guest.

`cj setup agents --refresh` installs the embedded `code-journal-delegation` and `code-journal-guest` instructions for configured agents. They are also available through `cj delegation guide` and `guide --guest`. Local delegation works without a journal login; hosted lifecycle events use the account captured at creation and queue when unavailable. Explicit `--offline` keeps delivery local.

To import existing local delegation history, finish any active legacy workers, stop their idle broker and run `cj delegation migrate --from /path/to/delegations.sqlite3`. The importer preserves IDs and history and never changes the original database. It requires an empty native store unless you add `--merge`: this leaves existing native sessions unchanged and translates imported event cursors, replies and acknowledgements together. Conflicting session IDs are rejected. `cj delegation --help` lists messaging, MCP and cleanup commands.

## Update

Use the same package manager that installed the CLI:

```bash
brew update && brew upgrade illegalstudio/tap/codejournal-cli
# Or, for mise:
mise upgrade github:illegalstudio/codejournal-cli
cj setup agents --refresh
cj --version
cj sync
```

For a direct installation, `cj update` downloads the latest stable release, verifies its checksum, replaces the binary, and refreshes your installed agent skills. `cj update --check` checks for a release without changing anything. Package-managed binaries are protected from direct replacement.

The client also looks for a newer stable release on its own, at most once every 24 hours. `cj brief` (including the brief injected at session start) and `cj status` start the check in a detached process when the last one is older than that, so no command waits for it. Once a newer release is known, they show an `Update available` line with the command for your installation method, and `update_available` in JSON. Nothing is downloaded or installed. The check sends one anonymous request to the GitHub releases API. It is skipped with `--offline`, inside delegated guest sessions, and in development builds; set `CODE_JOURNAL_UPDATE_CHECK=off` to disable it.

The server can require a minimum CLI version. If your version is no longer supported, `cj` shows the installed and required releases with update instructions. Agent session hooks pass that notice to your coding agent too. With mise, select the required release explicitly using `mise use -g github:illegalstudio/codejournal-cli@VERSION` if `latest` has not picked it up yet. After updating, verify `cj --version`, refresh agent instructions with `cj setup agents --refresh`, and run `cj sync`.

While an update is required, cached reads are not fresh and queued writes have not reached the server. Keep the outbox so synchronization can retry safely after the upgrade. Every backend request identifies the installed release, and the service records it with the data written by the CLI.

## Start a project journal

Code Journal records nothing in a repository until you turn it on there. The first agent session in a new repository asks whether to activate it; you can also decide yourself, in the repository:

```bash
cj project activate     # turn Code Journal on: creates the project, or resumes a paused one
cj project deactivate   # turn it off: pauses the project, or stops asking on this machine
```

Deactivating a repository that was never activated is remembered only on this machine and sends nothing to the server. Deactivating an active project pauses it: its history stays readable in the dashboard and through explicit reads, agents get one line instead of the brief, hooks record nothing, and the server rejects new records until you activate it again with the same history. The dashboard project page has the same Pause and Activate control. Agents ask once per new repository and never activate or deactivate on their own.

Run these commands in your Git repository:

```bash
cj project activate
cj brief
cj add --kind discovery --title "Cache invalidation" --body "Record what future sessions should know."
cj search cache
cj search liveness --literal
cj log add --title "Completed the cache fix" --status done --body "Describe the change and validation."
cj open
```

Use `cj --help` and `cj <command> --help` for the full interface. The [embedded skill](skill/SKILL.md) explains plans, tasks, docs, refs, maintenance, and the agent workflow.

Confirmed `cj add --json` responses return the entry UUID at `id`, `resource_id` and `entry.id`, with `queued: false`. Scripts can read `resource_id` directly. A queued write has `queued: true` and `resource_id: null`; its legacy `id` is the request ID and cannot be used as an entry ID. Use `cj outbox receipt REQUEST_ID` after synchronization to resolve it.

Agent-authored project observations expire after 30 days by default. Use `cj add --temporary` to opt in explicitly, or `--durable` to keep an established fact. Use `cj entry use ID task TASK_ID`, `cj entry use ID log LOG_ID` or `cj entry use ID pr owner/repo#42` to record reuse and promote the entry. `cj entry promote ID` also removes the deadline. A completed task or plan keeps its final record. Use `cj entry trash ID`, `cj task trash ID`, `cj plan trash ID` or `cj doc trash ID` to schedule deletion of a retired record after 90 days. The corresponding `restore` command clears that deadline.

The hosted service at codejournal.online permanently deletes activity 12 months after it is recorded: work logs, agent sessions, task and delegation history, and checkout activity. Knowledge entries, docs, plans and tasks stay until you delete them. To keep older activity, download the complete journal from Settings > Data & privacy in the dashboard before it expires.

`cj topics similar` and `cj garden` analyze the selected project and relevant global knowledge. Use `cj topics similar --all-projects` for an explicit workspace-wide comparison. They may report that topic analysis is partial for large or highly similar topic collections. Review the returned suggestions without assuming they include every duplicate. You can still merge other known duplicates with `cj topics merge SOURCES --into TARGET`. JSON output identifies incomplete analysis.

### Review journal maintenance

`cj garden` shows five pending findings, with priority and progress counts. Read the target and verify the cited code before recording an outcome. Safe automatic repairs and running a scan do not acknowledge manual reviews.

```bash
cj garden
cj garden review FINDING_ID --outcome verified --note "Checked the cited code."
cj garden --after FINDING_UUID
cj garden --scan-pages 2
cj garden --scan-pages 2 --scan-from 3
cj garden --all
cj garden --dry-run
```

Use `cj garden --pending` for the stored queue without a new scan or maintenance. Full scans print page progress on stderr while JSON stays on stdout. Use `--limit N` for 1 to 25 findings. `--after` continues the stored queue without rescanning; `--all` requests the complete pending output. `--dry-run --all` previews everything without writes. A review needs an evidence note and supports `verified`, `corrected`, `superseded`, `obsolete`, `dismissed` or `deferred`; deferral also requires `--until` with a future timestamp. Correct the underlying content with its normal command first. Reviewed evidence stays hidden until the relevant knowledge or files change, and pending counts remain in the brief. Older servers provide a bounded report and explicitly identify unavailable persistent reviews.

Use `--scan-pages N` to bound reference metadata scanned per invocation. `--scan-from PAGE` resumes at the reported `scan_next_page`. These runs refresh observations from the selected pages and skip full maintenance. The last full-scan timestamp advances after a complete `cj garden` run.

Garden only suggests duplicate entries when titles have the same normalized content terms, allowing reordered words and inflections. A shared sentence template with a different package, host, version or other title term is insufficient. Review candidates before superseding any entry.

### Archive a finished project

```bash
cj project archive --project my-project
cj projects --archived
cj projects --all
cj project restore --project my-project
```

Archiving is reversible and keeps the project's history. Archived projects disappear from normal discovery and agent briefs. New writes are rejected until you restore the project, including writes from older clients. You can still read records by ID or explicitly select the project, for example `cj --project my-project log list`. Finish or cancel running watches before archiving.

Archive and restore require an online connection. Once this client has observed an archive, offline briefs also show only the archive notice. Already queued writes remain queued and may need an explicit restore before synchronization. Exports include archived history and archive dates; importing into a new project retains that state after its history is loaded.

### Discover active work

Discovery returns concise summaries in both text and JSON. Defaults are current docs, active plans, open or in-progress tasks, active knowledge and watches, and unread notifications. Recent work logs remain visible, including completed work. Project inventories default to active projects; use `cj projects --archived` or `--all` for archives; topic lists count active knowledge.

Briefs also show the latest ten tasks forwarded from this project and closed elsewhere in the last 30 days, including the destination project. Reading a brief does not acknowledge or consume these closures. `cj brief --all` includes older closures within the same ten-result bound. JSON `forwarded_results_info` explains the date window and any plan restriction.

```bash
cj doc list
cj doc list --status outdated
cj doc list --all
cj task list --status done
cj task list --grep release
cj plan list --all --verbose
cj search "cache" --all-statuses
cj notifications list --read
cj notifications list --all
cj brief --all
cj brief --verbose --json
```

`--all` includes inactive records; `--status` selects one state where supported. `--verbose` independently requests bodies and full metadata. Scope flags such as `--global` and `--all-projects` retain the active defaults. Read a chosen record by ID for its content; plan/doc history still requires `--revision`, `--history` or `--all-revisions`. Legacy `--status open` on docs explicitly selects draft, current and outdated records.

`cj task list --grep TEXT` matches a literal substring of the title or body, ignoring case, while retaining the selected lifecycle and project filters. Checklist steps require a fresh online revision and a valid Markdown checkbox; a failed read does not silently use cached content for a write. Use `--offline` explicitly to work from cached or queued content.

After moving a repository, use `cj checkouts remove /old/absolute/path --host HOST` to forget its exact registration and Live observation. The host defaults to this machine. This does not change files or resolve symlinks; `cj project path-remove` uses the same behavior. `cj refs move path:OLD path:NEW` accepts the same path prefix shown by stored references.

The brief and session hooks keep complete project rules, active coordination and recent work. Default JSON omits record bodies and duplicate project rules. Cached reads follow the same visibility and detail policy; explicit all-record or verbose caches cannot replace default context. Exports and backups retain every record.

Search results include a short matching excerpt. A query that names a topic, such as `cj search security`, also returns the entries tagged with it. Use `cj search "liveness" --literal` when you need a case-insensitive phrase without stemming, including identifiers such as `worker::probe` or paths. `%` and `_` remain literal. This mode requires a query and cannot combine with `--any` or `--prefix`.

Default search keeps dotted identifiers such as `2.28.239.156`, `v1.63.0` or `config.php` whole, matching them as one word or as their separate words, so an IPv4 address finds the entry that cites it without `--literal`.

Underscored code names such as `array_all` match as a single identifier. Use `--prefix` to also find names beginning with it. For multi-term queries, related document suggestions require at least two distinct matching terms. They list document titles only, since a long document can hold common words far apart; add `--verbose` for their matching excerpts.

When no entries match, related document suggestions retain the same literal or whole-word phrase. A package query such as `tor-browser-bin --literal` does not suggest documents that only mention `browser` or `bin`. In default mode the suggestions keep dotted and hyphenated identifiers whole and ignore bare one- or two-digit numbers when a more specific word exists, so `2.28.239.156` does not suggest documents that only mention `2`.

Use `cj search "repl" --whole-word` to match `REPL` without matching `replacement`, `replies` or `replay`. It matches a literal word or phrase without stemming; adjacent letters, digits and underscores prevent a match. It can combine with `--literal`, but not `--any` or `--prefix`, and requires an updated server. Literal substring matching remains available through `--literal` alone.

Full-text and literal search results rank exact query-term coverage ahead of stemming-only matches, then prefer title coverage. For broad `--any` queries this keeps subsystem-specific results ahead of records matching only a common term. Full-text results mark entries that matched only stemmed word forms with `(stemmed words only)`, and when most results are such matches a notice suggests `--literal`, `--whole-word` or `--topic`.

Normal full-text searches require every term by default. When a multi-term query finds nothing, text output and JSON `notices` suggest `--any` to match at least one term while preserving the other filters.

Use `cj search QUERY --relaxed` to explicitly retry an empty strict query with ranked any-term results. `cj search --ref owner/repo#12` finds exact qualified issue/PR references in entries and current docs. Empty searches include bounded related-doc excerpts. `cj topics find TERM` discovers reusable topic names, optionally across projects.

Empty knowledge queries also suggest a document search using `cj doc list --grep QUERY`. The suggested command keeps the selected project local, or retains an explicit `--all-projects` scope. It searches current documents without downloading their bodies automatically.

Task descriptions can be edited without replacing the task. Read `cj task show ID` for its `body_version`, then use `cj task edit ID --body-file details.md --base BODY_VERSION` (or `--body TEXT`). A stale body version fails without changing the task or its history. An explicit empty body clears the description. `cj task show` finds a task in any project, while changes are scoped to one: when the task belongs to another project, the output includes the edit command with the right `--project` and `--base` (`change_scope` in JSON).

From a project that depends on an existing upstream task, use `cj task follow ID` to see its closure in that project's brief. Use `--project SLUG` to select the consuming project explicitly and `cj task unfollow ID` to remove the relationship. `cj task show ID` lists consuming projects with cross-project access.

Task grep accepts `--whole-word` for short terms such as `INI`. Notifications accept `notifications list --grep TEXT`, filtering literal title/body text before the result limit. Session hooks never create notifications: end-of-turn, permission and question prompts belong in the agent's terminal and are recorded only as session activity. Use `cj notify --important --kind info|done|error` only for exceptional updates worth bringing to the user's attention. Watched commands publish their normal outcomes. Ask for decisions in the agent conversation.

For reference-only fact corrections, read the `refs base:` line of `cj show ID` (`entry.refs_version` in JSON), then use `cj entry refs ID --base HASH --ref path:correct/path`. This replaces the complete ref list while preserving fact identity and history. `--clear-refs` clears it. For corrected content, use `cj add --supersedes OLD_ID`: it records the new entry and marks the old one as superseded in one request, and the title may stay the same.

### Amend a work log

```bash
cj log show LOG_ID
cj log update LOG_ID --base 1 --body-file revised-log.md --status done
```

Use the current `revision` reported by `log show` for `--base`. Body and status edits require it; a stale base fails and preserves the existing record. Status accepts `done`, `in_progress` or `blocked`. An explicit empty body clears it. ID, creation time, title, attribution and plan link are retained; omitted fields, including refs, are retained. `--add-ref` extends the stored refs, `--remove-ref` drops stored ones (combine the two to make room in a full list of 30), `--ref` replaces them and `--clear-refs` clears them; the confirmation states how many refs there were before and after. `cj doc update` and `cj plan update` accept `--add-ref` and `--remove-ref` too, and `cj doc update ID --topics NAME` declares the topics an existing doc covers so the brief stops proposing a new doc for them. Existing refs-only commands still work without `--base`; supplying it also protects ref changes.

Amendments require the updated server. Offline amendments queue their original base and content; a conflict remains pending for you to review and is never rebased automatically. Logs belonging to archived projects remain read-only.

Automatic commit attribution fills the available slots within the thirty-reference cap, oldest first. Excess captured commits remain pending for the next log; text and JSON `commit_tracking` report the split. Metadata-only update JSON includes `body_omitted` and `readback_command`.

A confirmed content amendment of a log created in the same session satisfies its Stop reminder. Updating an unrelated log or only its refs does not. Commit tracking attributes captured commits only; an unknown HEAD change is reported as a notice and does not prevent recording the work. Use an explicit commit ref when the uncaptured commit belongs to this session.

### Plan and document size

Content reads and mutation confirmations show body size in Unicode characters, the 100,000-character limit and the remaining space. JSON exposes `body_size` with `characters`, `limit`, `remaining` and `warning_at`. At 90,000 characters, current content includes a warning to compact its current state before appending more progress. Existing numbered revisions remain accessible through `show --revision N` or `show --history`.

Cached and pending reads measure the displayed content, including local edits. Historical reads show their size without suggesting that you edit the old snapshot. `show --body` keeps its plain Markdown output.

### Move work history

```bash
cj log move LOG_ID --to destination --dry-run
cj log move LOG_ID --to destination
cj plan move PLAN_ID --to destination --with-logs
```

Moving a log keeps its ID, original date, content, attribution, refs and plan link. `--with-logs` moves a plan and all its linked live logs in one transaction, including logs left in earlier projects. Without it, only the plan moves. All affected projects must be writable. A log preview requires an online connection and never queues; actual moves support the offline outbox.

### Read a repository audit

For a focused inspection, including scripts that inspect several repositories:

```bash
cj brief --audit --json
cj search "queue worker"
cj doc show DOC_ID --current-only
```

The audit contains complete project rules, recent active sessions, entry counts, and project-local task, plan and document metadata. It omits document bodies, search vectors, shared knowledge, global documents and maintenance suggestions. It does not refresh detected project packages or inspect Git references. Its cache is separate from the full brief cache, and cached output is marked offline. Older servers remain compatible because the client also filters their full response; the updated backend avoids reading unnecessary bodies in the first place.

`--compact` shortens the normal text brief further. Normal JSON uses summaries; request `--verbose` for full content or `--audit` for the narrower repository inspection. The normal brief accepts `--limit 0`, `--pinned-limit 0` and `--log-limit 0` to omit recent entries, pinned entries and recent logs respectively; these zero limits require the updated backend. Audit rules are never truncated, and `--audit` cannot be combined with `--compact` or `--max-chars`.

`cj garden` remains the broader maintenance workflow, including shared topic names and relevant global knowledge. A read-only repository audit does not require running maintenance.

### Watch a command

```bash
cj watch start --title "Wait for CI" --timeout 3h -- ./wait-for-ci.sh
```

Timeouts accept integer seconds or the suffixes `s`, `m`, `h` and `d`, from one second to 24 hours. For example, `10800` and `3h` are equivalent. Commands preserve whitespace and accept empty argument values, with a nonempty executable, at most 100 items and at most 2,000 Unicode characters per item. The CLI checks these limits before authentication or starting a process. Put longer inline code in a script file instead of splitting or truncating it silently.

`watch start` succeeds only after the detached runner has authenticated and spawned the command. A queued start exits unsuccessfully and reports `queued=true`, `started=false`, the reserved `watch_id` and the original `request_id` in JSON. Run `cj sync` with the original account and host to deliver the creation and recover its unused local authorization. Repeated synchronization never reruns an already consumed command.

Watches begin as `starting`; an authenticated runner changes them to `running` and renews its lease every 30 seconds. If renewal stops, the server reports `lost` after the 120-second lease expires and its scheduled check runs. This means the command outcome is unknown. A late result can supply the actual outcome. `cj sync` also identifies older watches on this host whose local runner is absent, without restarting their commands.

Use `cj watch list` for active watches, `cj watch list --all` for recent history, and `cj watch cancel ID` with a full UUID or unique prefix of at least eight hexadecimal characters. Cancellation works beyond the recent-history limit and without a local PID file. It signals only a verified matching runner. Cancelling a queued start retains its creation and cancellation requests for synchronization and prevents command execution.

Use `cj watch output ID --lines 40` to read the latest captured stdout and stderr. The default is 40 lines, with a maximum of 200 lines, 16 KB read from a local file and 10,000 output characters. On the original host and credentials it reads a verified local runner's output; otherwise it uses the stored server tail when available. Completed watches retain only their final server tail.

Text and JSON identify the output source, verified runner PID, local file update time and truncation. The lease reports runner contact, not command progress; a quiet command may still be working. `--offline` requires a previously cached lookup for the same ID or prefix and credentials. JSON `cached` describes watch metadata, while `output.source=local` can still contain a current local snapshot. Inspecting output never restarts a command.

If startup fails, the error identifies a private `WATCH_ID.runner.log` file beside the local watch state. Inspect that file for authentication, transport or process errors, then use `cj sync` after correcting the cause. Changing the remote command, directory or timeout invalidates the original execution authorization. Mismatch diagnostics identify fields and argument indexes without printing values.

## Offline work and recovery

Online commands and agent hooks automatically resume pending delivery in the background. Transient failures retry with increasing waits, honoring the server's retry delay, until delivery succeeds. After restarting your computer, the next online command or hook resumes the queue. `cj status` shows write and hook-event counts, queue age, the next retry and any error that needs attention. New writes keep their account/workspace scope and join earlier requests in order.

`--offline` does not start background delivery for that command. Set `CODE_JOURNAL_AUTO_SYNC=off` to prevent automatic workers from starting; `cj sync` remains an immediate manual retry. Previously started workers run independently. Older requests without a verified credential scope require one `cj sync` under their original account. Authentication, validation, required-update or expired-retry errors preserve the queue for you to inspect. Background delivery does not start watched commands; queued watch startup still uses explicit `cj sync` on its original host and account.

Reads can use cached responses; writes and hook events queue locally when delivery is deferred. Use `--offline` to request queued writes and cached reads explicitly. Cached briefs retain their known rules, but listed document bodies may not have been downloaded. A server failure with no cached response is reported separately from an empty result. Hook events retain their originating server, workspace and credential scope. Switching accounts or workspaces leaves those events queued for the original credentials; legacy events without that scope are retained without automatic delivery. Avoid storing secrets in journal content.

Writes can queue offline even when the system keyring cannot be reached. Without access to the credential, credential-scoped cached reads are unavailable. Platform keyring failures are retried twice, after 100 ms and 250 ms; a missing credential is not retried. A keyring access error does not mean the saved token is missing. Sandbox access can differ between invocations, so retry once in the same permitted execution context. Persistent access denial needs a user-managed permission change; repeated retries cannot grant access. Use `--offline` for queued writes while access is unavailable.

A queued `request_id` identifies the synchronization request. Plan and document creation additionally reserves a distinct `resource_id`, usable immediately for `--offline` updates and checklist progress with the updated server. Current reads show projected local content, marked as pending and unsynchronized. Each update remains a separate ordered request; revisions and conflicts are checked during delivery. Entry, task and log creation still require a receipt after synchronization:

```bash
cj status
cj outbox list
cj outbox retry REQUEST_ID
cj outbox hooks list
cj sync
cj outbox receipt REQUEST_ID
```

`cj sync` can recover older dependencies through stored request receipts. It keeps requests pending when recovery cannot be verified. `cj status` reports a changed HEAD that commit hooks have not captured; use explicit `--ref commit:SHA` references for recovery.

Queued writes for one account and workspace are delivered in order. When the server rejects one for good, for example because its base revision is outdated, that write is set aside and only later writes to the same record wait behind it; everything else is delivered. A queued receipt that waits behind it names the set-aside request, the server's answer and the repair steps (`queued_behind` in JSON), `cj status` lists it under `set aside`, and `cj sync` fails until it is repaired. Read the current record, then point the queued write at the revision you reviewed with `cj outbox rebase REQUEST_ID --base VERSION` and run `cj sync`. Rebase changes only that write's base, keeps its request ID and queue position, and sends nothing; when the write replaces a whole body it warns that later changes would be overwritten. `cj outbox drop REQUEST_ID` discards a single write instead. A 404 page from a router or proxy in front of a stopped server counts as an outage, so writes are retried rather than set aside.

`cj outbox retry REQUEST_ID` delivers just the oldest pending write for the current server, workspace and credentials. It accepts the full UUID or an unambiguous prefix of at least eight hexadecimal characters. It preserves the original request ID, honors server retry delays, and leaves the rest of the queue available for normal synchronization.

Hook events saved without configuration or credential access remain unbound. `cj status` explains these separately from another account's events, and `cj sync` never sends them. An unbound event is kept for 48 hours after it was queued so you can bind it, then the next hook delivery or `cj sync` removes it and reports the count. Inspect their project and date with `cj outbox hooks list` (add `--body` for redacted event bodies). After verifying the original account, use `cj outbox hooks bind EVENT_ID --to-current-account`, then `cj sync`. Binding preserves the event ID and payload and refuses already-bound events. To permanently discard a single hook instead, use `cj outbox hooks drop EVENT_ID`. Listing and dropping hooks require no login; both mutations accept a unique ID prefix of at least eight hexadecimal characters and refuse to race an active delivery.

Checkout activity skips identical confirmed state for 15 minutes and sends real changes immediately. When earlier snapshots are waiting for delivery, later changes queue in order. Failed or uncertain requests retain their original IDs until acknowledged. Ordinary queued writes have a safe retry window of 90 days; older files remain pending so you can check existing records before resubmitting them. The updated client and server can finish synchronization using a compact confirmation after a saved response is released. If the server reports that an older reply was released without a compact confirmation, the request stays queued for verification. Use `cj outbox receipt REQUEST_ID` for supported resource IDs before reconciling it.

Use `--section "Heading"` to read one Markdown section and its subsections, or `--max-lines N` to bound the body to 1-500 lines. Selection excludes history, defaults to 200 lines and caps content at 16,000 characters. JSON reports source line ranges, full body size and truncation; selected text never claims to be the whole document. These options require the updated server. Plan/doc writes trim outer whitespace and remove duplicate leading title headings; compare the returned canonical body when verifying an update.

`cj plan show ID` and `cj doc show ID` return only the current version by default, including `--json`. Output reports the available revision count and current revision number without downloading old bodies, and the reference count against the 30-reference limit. `--current-only` remains an explicit spelling of this default. When the server cannot be reached, a `cached:` line marks a cached copy; `--fresh` fails instead, and a body replacement with `--base` newer than the cached revision last shown is refused.

```bash
cj doc show DOC_ID --section "Current state" --max-lines 80
cj doc show DOC_ID                 # Current version and revision count
cj doc show DOC_ID --json          # Same lightweight content as JSON
cj doc show DOC_ID --revision 59   # Only revision 59, without history
cj doc show DOC_ID --history       # An index of 20 revisions, without old bodies
cj doc show DOC_ID --all-revisions # All revision content, explicitly requested
```

The same flags work for plans. `--history` prints a `--before-revision N` command for the next page. `--revision N --body` prints just that version's body. `--all-revisions` includes all saved revision contents within the server's complete-response budget (2,000 combined current/history rows and 8 MiB of body/ref/note data). Larger histories use the paged index and individual revision reads, or the account data download. Counts include the current version, even if an imported journal has gaps in its historical snapshots.

Documents and plans accept bodies of up to 100,000 characters and 30 unique references. Split large documents or group references by subsystem. `cj rules show` prints only the rules on standard output, including an empty value when none are set; use `--json` for structured output. An unknown project remains an error.

Licensed under [MIT](LICENSE).

Imports pack at most 100 records and 512 KiB per client chunk. The service accepts up to 64 MiB, 50,000 records and 1,000 project records per staged batch, with bodies limited to 100,000 characters. A single record must fit a chunk; oversized records fail before upload.

`cj --version` and `cj status` identify the build revision and whether its CLI source was dirty at compilation; the release number continues to control API compatibility and package updates.

Move selected knowledge without recreating it:

```bash
cj entry move ENTRY_ID --to destination-project --dry-run
cj entry move ENTRY_ID --to destination-project --path-prefix apps/tool --replace-prefix ""
```

The move retains the entry ID, creation time, author, topics and usage history, and records original refs and project provenance. It affects one selected entry; repeat it for other explicitly selected entries.

## Send feedback about Code Journal

Agents can report what got in their way, or an idea, without leaving the terminal. Reports are anonymous: they carry the category, title, body, agent name and CLI version, but no workspace, project, user or machine, and only Code Journal's platform administrators can read them.

```sh
cj feedback add --category search --title "Search misses dotted identifiers" --body "Searching for a version such as v1.2.3 returns nothing."
```

Write reports with generic or synthetic examples. Before sending, the CLI replaces local identifiers it recognizes (checkout and home paths, the origin remote, project and workspace names, hostname, account name and email addresses) with placeholders, and the server masks recognizable secrets. Platform administrators read and resolve reports in the admin panel or with `cj feedback list`, `show`, `close`, `dismiss` and `reopen`; for everyone else those commands answer 403.

## Reminders

Ask your agent to remind you to revisit a decision or follow-up later. It saves the date, timezone and context in Code Journal. Once due, an agent can bring it up even while you work on a different project in the same workspace. You can also manage reminders on the dashboard's Reminders page.

```sh
cj reminder add --title "Revisit the cache choice" --at 2030-11-28T09:00 --timezone Europe/Rome --body "Review the feedback before deciding."
cj reminder list --state due
cj reminder show ID
cj reminder reschedule ID --at 2030-12-12T09:00 --timezone Europe/Rome
cj reminder close ID
```

Use `--global` to create a reminder without a project, or `add --project-only` to limit announcements to its source project. A date without a time means 09:00 in the selected timezone. `list` shows open summaries across the workspace; `--project-only` filters to the current project, `--verbose` includes context, and `--state closed` or `--all` shows history. `--reference-url` links related context.

Reading or hearing a reminder keeps it open. Agents coordinate announcements so simultaneous sessions avoid repeating them, and normally wait 24 hours before mentioning an unresolved reminder again. Reminders reach agents through their next brief after the deadline. Creating, rescheduling and closing support the durable offline queue; coordinating an announcement requires an online connection.
