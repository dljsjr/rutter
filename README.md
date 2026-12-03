# rutter

rutter searches the session files of coding agents: the JSONL record of each message, tool call and tool result. It reads the files that [pi](https://github.com/earendil-works/pi), Claude Code and the [Codex CLI](https://github.com/openai/codex) write. Use it to find previous discussions, decisions and tool output.

rutter reads the files again for each query. It keeps no cache and no database, and it never changes the files. In one measurement, a search of 700 MB of sessions took about 0.3 seconds.

- Keyword search ranked with BM25, or regular expressions, over user and assistant text, thinking, tool calls, tool results and extension messages.
- Unicode normalization, so `Harbor`, `ＨＡＲＢＯＲ` and `harbor` match the same text.
- A count of matches in the kinds of text that a search left out, so an empty result does not hide a discussion in tool output.
- Tool calls with their outcome, and the failed calls with `tools --errors`. Failed requests that stopped the agent, with `--kinds error`.
- Scope by project, session and time. Sub-agent sessions with `--nested`. By default, the session that runs rutter is left out, so an agent does not find its own prompt.
- Plain text for people, and JSON and TOON documents for scripts and agents.

| Command    | What it does                                                          |
| ---------- | --------------------------------------------------------------------- |
| `search`   | Finds the blocks of text that contain each keyword or match a pattern |
| `show`     | Shows all the messages around one entry of a session                  |
| `sessions` | Shows the sessions, newest first, with the last entry of each one     |
| `tools`    | Shows the tool calls, newest first, and which of them failed          |
| `skill`    | Shows the agent skill that matches the binary, or installs it         |

## Install

rutter runs on macOS and Linux.

For your agents, install rutter and its [skill](skills/rutter/SKILL.md), which tells the agent when and how to search, for your harness: the program that writes the session files.

| Harness     | Install                                                                                   |
| ----------- | ----------------------------------------------------------------------------------------- |
| pi          | `pi install git:github.com/dljsjr/rutter`                                                 |
| Claude Code | `claude plugin marketplace add dljsjr/rutter`, then `claude plugin install rutter@rutter` |
| Codex       | Install rutter for your shell (below), then run `rutter skill install --global`           |

The pi package and the Claude Code plugin put `rutter` on the agent's `PATH` and build it from source, so they need a Rust toolchain, for example from [rustup](https://rustup.rs).

For your shell:

| Method                                                         | Install                                                                |
| -------------------------------------------------------------- | ---------------------------------------------------------------------- |
| A release archive, with no build                               | Download it from [Releases](https://github.com/dljsjr/rutter/releases) |
| [cargo-binstall](https://github.com/cargo-bins/cargo-binstall) | `cargo binstall rutter`                                                |
| crates.io                                                      | `cargo install rutter --locked` (Rust 1.100 or later)                  |

Each Linux release has a glibc build, which needs glibc 2.35 or later, and a slower static musl build. `rutter skill install` copies the skill that matches the binary into your project. [Install rutter](docs/install.md) covers updates, removal and build problems.

## Quick start

The repository holds invented sessions in `fixtures/`. From the root of a clone:

```sh
cargo build --release
./target/release/rutter --root fixtures/sessions search --keyword harbor
```

The output ends with the last hit and a summary:

```text
3. 2026-01-02T09:00:05.000Z  assistant  session bbbbbbbb-0000-4000-8000-000000000002  entry b5  score 0.33
    …sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward throug…

3 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.
Scope: 2 sessions; harness pi.
```

`Not searched` counts the matches in the kinds of text that the search left out. To read the messages around a hit, give its session id and entry id to `show`:

```sh
./target/release/rutter --root fixtures/sessions show bbbbbbbb-0000-4000-8000-000000000002 --around b5 --before 1 --after 1
```

## Examples

Without `--root`, rutter reads the store of the harness that runs it: pi, Claude Code, or Codex. `--harness` names another. [Session stores](docs/harnesses.md) gives each default location.

```sh
# Sessions of this project that contain both keywords
rutter search --keyword 'retry limit' --project .

# Also search tool calls, tool results and thinking
rutter search --keyword 'connection refused' --kinds all --project .

# One day, sub-agent sessions included
rutter search --keyword deploy --since 2026-11-10 --until 2026-11-10 --nested

# Where did we leave off? List the latest sessions, then read the end of one
rutter sessions --project . --limit 5
rutter show <SESSION_ID> --around <LAST_ENTRY_ID> --before 10 --after 0 --kinds user,assistant

# Failed tool calls since a day, with their full output
rutter tools --errors --since 2026-11-10 --full

# Another harness's store
rutter --harness codex sessions --limit 5
```

A keyword matches part of a word in any case, and a block must contain every keyword. One to three rare keywords work best. [Search past sessions](docs/search-history.md) has more examples.

## Output for scripts and agents

`--format json` and `--format toon` print one document in place of text. TOON is a compact form of JSON for language models; in one measurement its documents were 26% to 34% smaller in tokens. Each document starts with `schema_version` and holds the ids that a later `show` needs:

```sh
rutter --root fixtures/sessions --format toon sessions --limit 1
```

```text
schema_version: 1
sessions[1]{session_id,last_activity,last_entry_id,started,cwd,name,user_messages,assistant_messages,first_user_snippet}:
  aaaaaaaa-0000-4000-8000-000000000001,"2026-01-02T09:01:05.000Z",a15,"2026-01-01T09:00:00.000Z",/Users/me/proj/a,null,5,3,Amber garden plans grow.
total: 2
scope:
  sessions: 2
  harness: pi
  …
```

[Command reference](docs/commands.md) gives every key.

## Use rutter from an agent

With the package or the skill installed, ask your agent things like:

- "Do you remember what we decided about the cache?"
- "Where did we leave off on this project?"
- "What did we do yesterday?"
- "When did the extension send each notification in this session?"

The agent answers from the sessions that it finds, and tells you when the evidence comes from a previous session.

## Limits

- No phrase search.
- One command reads one harness.
- `show` prints full text, tool output included, so a large window can be long.

## Documentation

| Page                                           | Use it to                                                         |
| ---------------------------------------------- | ----------------------------------------------------------------- |
| [Install rutter](docs/install.md)              | Install, update or remove rutter, and fix a build problem         |
| [Search past sessions](docs/search-history.md) | Find a discussion, the end of a session, or failed tool calls     |
| [Command reference](docs/commands.md)          | Look up each command, option, kind of text and output format      |
| [Session stores](docs/harnesses.md)            | See where rutter finds the sessions of each harness               |
| [How rutter works](docs/design.md)             | Understand why rutter reads the files directly and keeps no cache |
| [Contributing](docs/contributing.md)           | Build rutter, run the checks, and see what CI checks              |
| [Release rutter](docs/releasing.md)            | Make a release, as the maintainer                                 |

## License

Copyright © 2026 Doug Stephen.

The program (source code, tests, fixtures, packaging and scripts) is licensed under the [GNU Affero General Public License, version 3 only](LICENSE). The documentation in `README.md` and `docs/`, and the agent skill in `skills/`, are licensed under [CC BY 4.0](LICENSE-DOCS).
