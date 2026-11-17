# rutter

`rutter` is a DuckDB-backed CLI for searching the session history of coding agents. It reads the JSONL session files of Pi and Sandpiper, and those of Claude Code. It aims to replace the old session-memory skill.

rutter reads the session files on every query. It never modifies them and keeps no cache. DuckDB extracts text in memory. Rust matches and ranks the results.

rutter finds evidence in raw transcripts. A memory store keeps selected typed facts. rutter does not write to the memory store.

## Build and search

The build needs Rust. Running rutter also needs the `duckdb` command, version 2.0 or later, on `PATH`.

```sh
cargo build --release
./target/release/rutter search --keyword 'compaction threshold' --limit 5
```

To put `rutter` on `PATH` in your own shell, install it into `~/.cargo/bin`. Run the same command again after each change, because the installed copy does not follow the repository:

```sh
cargo install --path . --locked
```

## Install for agents

The repository is also a pi package and a Claude Code plugin. Either one gives agents the `rutter` command and the [companion skill](skills/rutter/SKILL.md), which teaches them the commands for common questions about past sessions. Both need a Rust toolchain and the `duckdb` command, version 2.0 or later, on the machine.

Install from GitHub:

| Harness         | Install                                                                                       | Update                               |
| --------------- | --------------------------------------------------------------------------------------------- | ------------------------------------ |
| pi or Sandpiper | `pi install git:github.com/dljsjr/rutter` or `sandpiper install git:github.com/dljsjr/rutter` | `pi update` or `sandpiper update`    |
| Claude Code     | `claude plugin marketplace add dljsjr/rutter`, then `claude plugin install rutter@rutter`     | `claude plugin update rutter@rutter` |

Each harness works from its own clone and builds it with `scripts/setup.sh`: pi when it installs or updates the package, and Claude Code at the start of the first session after an install or update, in the background. A Claude Code session reports a failed build to the agent. Until the build finishes, `rutter` says that it is not built yet.

Both harnesses put the package's `bin/` after the directories already on `PATH`. A `rutter` that you installed yourself, for example with `cargo install`, therefore comes first. Keep it current, or remove it, so that it matches the skill.

## Develop the package

To try a checkout in one session without installing it, run one of these from the repository root:

```sh
sandpiper -e .
claude --plugin-dir .
```

Both load the checkout in place and copy nothing. At the start of each session, `scripts/setup.sh` rebuilds `target/release/rutter` when a source file is newer than it, and does nothing otherwise. A pi package installed from a local path behaves the same way, at every session start of every agent, so agents then run whatever the checkout holds.

Do not install the checkout through a Claude Code marketplace added from a local path. Claude Code then copies the whole checkout, `target/` and `.jj` included, into its plugin cache.

The default session root is Pi's, `$HOME/.sandpiper/agent/sessions`. `--root` names another root. To search the included fixtures instead:

```sh
./target/release/rutter --root fixtures/sessions search --keyword harbor
```

This prints three hits, followed by:

```text
3 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.
Scope: 2 sessions; harness pi.
```

## Search an isolated session store

A root has one folder for each working directory. Some agents keep their session files directly in one directory instead, as Pi's own `--session-dir` option writes them. Name such a directory with `--session-dir`:

```sh
rutter --session-dir ~/agent-sessions search --keyword 'compaction threshold'
rutter --session-dir ~/agent-sessions show <SESSION_ID> --around <ENTRY_ID>
```

`--session-dir` works with every command. It cannot be used with `--root` or with `--project`.

## Read another harness's sessions

A harness is a program that writes session files. `--harness` says which one wrote the store. Every command and option then works the same way.

| `--harness`   | Default root                      | Active session variable            |
| ------------- | --------------------------------- | ---------------------------------- |
| `pi`          | `$HOME/.sandpiper/agent/sessions` | `PI_SESSION_ID`, `PI_SESSION_FILE` |
| `claude-code` | `$HOME/.claude/projects`          | `CLAUDE_CODE_SESSION_ID`           |

Without `--harness`, rutter reads the harness that called it. A harness puts its name in the variable `AI_AGENT` for the commands it runs. `pi` and `sandpiper` give `pi`. A value that starts with `claude-code` gives `claude-code`. In a normal terminal, where `AI_AGENT` is not set, the harness is `pi`. The `Scope` line always names the harness that was read.

```sh
rutter --harness claude-code sessions --project . --limit 5
rutter --harness claude-code search --keyword 'compaction threshold'
rutter --harness claude-code show <SESSION_ID> --around <ENTRY_ID>
```

One command reads one harness. Things to know about Claude Code sessions:

- Tool results are `tool_result`, although Claude Code stores them in user entries. Text that Claude Code itself put into the conversation is `custom_message`. A message that you sent while the assistant was working is `user`.
- Claude Code writes one line for each part of a reply. rutter joins the lines of one reply into one entry, and the results of its tool calls into the next entry. An entry id is the `uuid` of the entry's first line.
- `show` stops at an entry with two entries after it. That is a rewind or an edited prompt, a failed request beside its retry, or text that Claude Code put in beside another message.
- A program that runs `claude -p`, such as a pi extension that uses Claude Code as its model, also writes sessions here. They repeat what the other program's own sessions hold. Inside a Sandpiper session, rutter leaves out the copies of that session together with the active session. It finds them through `PI_SESSION_FILE`.

## Search scope

Search defaults to visible user and assistant text. Each whitespace-separated keyword term must occur in a block. Matching ignores case and applies Unicode normalization. Results use BM25, a ranking method based on term frequency and block length.

`--kinds` sets the whole selection, in place of the default. `--exclude` removes kinds from that selection. To add a kind to the default, list the default too, as in `--kinds user,assistant,tool_call`. Both accept comma-separated lists and repeated flags.

| Kind             | Text searched               |
| ---------------- | --------------------------- |
| `user`           | User message text           |
| `assistant`      | Visible assistant text      |
| `thinking`       | Readable assistant thinking |
| `tool_call`      | Tool names and arguments    |
| `tool_result`    | Tool result text            |
| `custom_message` | Extension message content   |

```sh
./target/release/rutter --root fixtures/sessions search --keyword beacon --kinds tool_result
./target/release/rutter --root fixtures/sessions search --keyword harbor --kinds all --exclude thinking
```

`all` includes these six kinds. Each search counts matching blocks in conversation kinds outside its selection. It omits the `Not searched` line when all six kinds are searched.

Hits include a session id, entry id, timestamp, kind, score and snippet. `--limit` defaults to 20 and must be positive.

## Limit a search to a project, a session or a time

```sh
rutter search --keyword 'compaction threshold' --project .
rutter search --keyword 'compaction threshold' --project . --since 2026-11-10
rutter search --keyword 'compaction threshold' --session <SESSION_ID>
```

| Option             | Effect                                                                                          |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| `--project <PATH>` | Search the sessions that were started in that directory. It cannot be used with `--session`     |
| `--session <ID>`   | Search one session, by its complete id                                                          |
| `--since <TIME>`   | Search entries at or after that time                                                            |
| `--until <TIME>`   | Search entries before that time                                                                 |
| `--include-active` | Also search the session that the caller is running in                                           |
| `--nested`         | Also search the session files nested under each selected session, such as sub-agent transcripts |

`<TIME>` is a day, `YYYY-MM-DD`, or a timestamp with `Z` or an offset, such as `2026-11-10T14:00:00-06:00`. A day is a day in the machine's time zone. `--since` starts at the start of the day and `--until` runs to its end, so the same day in both options covers exactly that day.

`--project` selects the folder that Pi made for exactly that directory. Sessions started in a subdirectory are in another folder and are not included. The path is not checked against the disk, and symbolic links are not resolved.

Pi and Sandpiper set `PI_SESSION_ID` and `PI_SESSION_FILE` for every command an agent runs. rutter leaves that session out of a search, so that an agent does not find its own questions. When the caller is a sub-agent, a nested session, rutter also leaves out the parent session that started it, where its brief lives; the parent's other sub-agents stay searchable. `--include-active` and `--session` turn this off. In a normal terminal the variables are not set, and nothing is left out.

Every search ends with a `Scope` line. It gives the number of session files read, the harness, the filters as rutter understood them, and whether the active session was left out:

```text
Scope: 1 session; harness pi; project /Users/me/proj-b; since 2026-01-02T06:00:00.000Z; active session excluded.
```

## Search sub-agent transcripts

Sub-agents write their transcripts below the session that started them. fling, a pi extension, writes `<SESSION>/subagents/<NAME>-<ID>.jsonl`, and Claude Code writes `<SESSION>/subagents/agent-<NAME>-<HASH>.jsonl`. `--nested` adds these nested sessions to `search` and `sessions`:

```sh
rutter search --keyword 'contrast ratio' --project . --nested
rutter sessions --project . --nested --limit 8
```

rutter knows no extension's layout. A nested session is any `.jsonl` file below a session's directory, the directory named after the session file without `.jsonl`, whose first line starts a session of the harness. Its id is its parent's id, `/`, and its path below that directory, such as `aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f`. `show` and `--session` take that id. A nested session follows its parent: `--project` includes the nested sessions of the project's sessions, and the active session is left out with its nested sessions. The `Scope` line ends with `nested sessions included`.

## List sessions

`sessions` lists the sessions in scope, newest first. It takes the same scope options as `search`, and `--limit`, which defaults to 20.

```sh
rutter sessions --project . --limit 5
rutter sessions --since 2026-11-10
rutter --session-dir ~/agent-sessions sessions
```

```text
1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15
    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 5  assistant 3
    Amber garden plans grow.

1 session with entries.
Scope: 1 session; harness pi; project /Users/me/proj-a.
```

The first line gives the time of the last activity, the session id and the id of the last entry. The second gives the start time, the working directory and the numbers of user and assistant messages. The last is the start of the first user message. A session with a name has a `name:` line before it.

To read where a session ended, give its id and last entry to `show`:

```sh
rutter show aaaaaaaa-0000-4000-8000-000000000001 --around a15 --before 10 --after 0
```

With `--since` or `--until`, a session is listed when it has an entry in that time. The last activity, the last entry, the counts and the first user message then describe only the entries in that time. `--until` therefore shows where a session stood at that time.

## Read context around a hit

Use the complete session id and entry id from a search hit:

```sh
./target/release/rutter --root fixtures/sessions show bbbbbbbb-0000-4000-8000-000000000002 --around b5 --before 1 --after 1
```

This shows the full lighthouse paragraph, with the adjacent tool-call and user entries. The `>` marker identifies the requested entry.

`show` defaults to five conversation entries before and after the anchor. Both counts accept zero. It prints the six conversation kinds in full, without truncating text or collapsing whitespace.

The window follows parent links and skips metadata without spending the count. At a fork, it stops and prints continuation ids rather than choosing a branch. Stored state, system text, summaries, images and encrypted thinking are not printed.

## Structured output

`--format json` and `--format toon` print the result of a command as one document instead of plain text. TOON is a compact form of JSON for language models. The default is `text`. `--format` can come before or after the command.

```sh
rutter --format toon search --keyword 'compaction threshold' --project .
rutter --format json sessions --limit 5 | jq -r '.sessions[].session_id'
```

```sh
./target/release/rutter --root fixtures/sessions --format toon search --keyword harbor --limit 2
```

```text
schema_version: 1
hits[2]{session_id,entry_id,timestamp,kind,score,snippet}:
  aaaaaaaa-0000-4000-8000-000000000001,a13,"2026-01-02T09:00:03.000Z",user,2.08,Twin harbor signal.
  bbbbbbbb-0000-4000-8000-000000000002,b3,"2026-01-02T09:00:03.000Z",user,2.08,Twin harbor signal.
total: 3
searched[2]: user,assistant
not_searched[4]{kind,count}:
  thinking,1
  tool_call,1
  tool_result,1
  custom_message,1
scope:
  sessions: 2
  harness: pi
  project: null
  session: null
  since: null
  until: null
  nested: false
  active_excluded: false
```

A document holds the same facts as the text: the hits, the session rows or the context window, the totals, and, for `search` and `sessions`, a `scope` object with the facts of the `Scope` line. Every key is always present, and a missing value is `null`. Each document starts with `schema_version`. It changes when a key is renamed or removed, or when the meaning of a value changes. Errors stay plain text on standard error.

For `search` and `sessions`, TOON is a quarter to a third smaller than pretty-printed JSON, and somewhat smaller than the text. A `show` window is mostly long text, and plain text is its smallest form. [Sprint 7](.sandpiper/docs/sprints/sprint-07.md) lists every key and the measurements.

## Current limits

Search supports keywords only. Output is plain text, JSON or TOON. Pi supplies required entry metadata and parent links without cycles. rutter does not repair manually corrupted session graphs. It reads `<SESSION_ROOT>/*/*.jsonl`, and the nested session files below them only with `--nested`. Times must be absolute: there is no form such as `7d`.

Regex search, opt-in kinds, custom-type and tool-name filters, and JSONL, table and CSV output remain unimplemented. The [product requirements](docs/prd.md) distinguish the available behavior from the remaining requirements.

## Documentation

- [Product requirements](docs/prd.md)
- [Search design and measurements](.sandpiper/docs/research/search-design.md)
- [Implementation status and verification](.sandpiper/docs/work-plan.md)

## License

Copyright © 2026 Doug Stephen.

The rutter program, which is its source code, tests, fixtures, packaging and scripts, is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (AGPL-3.0-only). The documentation in `README.md` and `docs/`, and the agent skill in `skills/`, are licensed under the [Creative Commons Attribution 4.0 International License](LICENSE-DOCS) (CC BY 4.0).
