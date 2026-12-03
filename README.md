# rutter

rutter is a command-line tool that searches the session files of coding agents. A session file is the record of one agent session in JSONL. It contains each message, tool call and tool result of the session. rutter reads the session files that [pi](https://github.com/earendil-works/pi), Claude Code and the [Codex CLI](https://github.com/openai/codex) write. Use rutter to find previous discussions, decisions and tool output.

rutter reads the session files again for each query. It does not change the files, and it does not keep a cache. rutter gets the text from the files and then ranks the matches with BM25, a standard ranking method for text search.

rutter has five commands:

| Command    | What it does                                                          |
| ---------- | --------------------------------------------------------------------- |
| `search`   | Finds the blocks of text that contain each keyword or match a pattern |
| `show`     | Shows all the messages around one entry of a session                  |
| `sessions` | Shows the sessions, newest first, with the last entry of each session |
| `tools`    | Shows the tool calls, newest first, and which of them failed          |
| `skill`    | Shows the agent skill that matches the binary, or installs it         |

The repository is also a pi package and a Claude Code plugin. Each one gives an agent the `rutter` command and a [skill](skills/rutter/SKILL.md). The skill tells the agent how to use rutter for prompts such as "what did we decide about X?" and "where did we leave off?", and how to find evidence in a session, such as the time that a message arrived.

## What rutter does

Coding agents do not keep the content of a session after the session ends. The session files keep it: each prompt, decision, correction, command and tool result. rutter lets you and your agents search this record without an import step.

You can use rutter to:

- Find a previous discussion with a keyword search, then read all the messages around the best hit.
- Continue previous work. Show the latest sessions of a project, then read the end of one session.
- Find the output of a tool. Search the tool calls and the tool results, and not only the messages.
- Find the tool calls that failed, with the command and the end of its output.
- Examine what happened in a session, also in the session that is active now. For example, find each message that an extension added, and read the messages around it.
- Search the session files of sub-agents. A sub-agent writes its session file below the session that started it.
- Give data to scripts and agents. Each command can print JSON, or TOON, a compact format for language models.

## Features

- Keyword search with BM25 ranking in six kinds of text: user, assistant, thinking, tool calls, tool results and extension messages.
- Unicode normalization, so that `Harbor`, `ＨＡＲＢＯＲ` and `harbor` are the same keyword.
- Regular expression search with `--regex`, with the newest match first.
- A list of tool calls with the outcome of each call, and of the failed calls with `tools --errors`.
- The error messages of the failed requests to the model that stopped the agent, with `--kinds error`. A failed request that the harness retried by itself is left out.
- A count of the matches in the kinds of text that a search does not include. Thus an empty result does not hide a discussion in tool output.
- Scope by project, by session and by time. `--since` and `--until` accept a local day or a timestamp.
- No search of the active session. rutter does not search the session that operates it, so that an agent does not find its own prompt.
- The session files of pi, Claude Code and Codex, with the same commands and the same output.
- The session files of sub-agents, with `--nested`.
- Plain text to read, and JSON and TOON documents with a version number for scripts and agents.
- No cache, no database and no background process. The session files are the only record, and rutter does not write to them.

## Requirements

rutter operates on macOS and on Linux. It does not operate on Windows, because the package scripts use `sh`.

The pi package and the Claude Code plugin build rutter from source. For them, you must have a Rust toolchain, for example from [rustup](https://rustup.rs). To build rutter yourself, you need Rust 1.100 or later. The release archives need no Rust toolchain.

## Install

To give rutter to your agents, install the package for your harness. A harness is the program that writes the session files.

| Harness     | Install                                                                                        |
| ----------- | ---------------------------------------------------------------------------------------------- |
| pi          | `pi install git:github.com/dljsjr/rutter`                                                      |
| Claude Code | `claude plugin marketplace add dljsjr/rutter`, then `claude plugin install rutter@rutter`      |
| Codex       | Install rutter in your shell as the next table shows, then run `rutter skill install --global` |

The pi package and the Claude Code plugin build their own copy of rutter. pi builds rutter during the installation. Claude Code builds rutter in the background, when the first session after the installation starts. Until rutter is built, the `rutter` command shows a message that it is not built.

To use rutter in your own shell, install it in one of these ways:

| Method                                                         | Install                                                                |
| -------------------------------------------------------------- | ---------------------------------------------------------------------- |
| A release archive for Linux or macOS, with no build            | Download it from [Releases](https://github.com/dljsjr/rutter/releases) |
| [cargo-binstall](https://github.com/cargo-bins/cargo-binstall) | `cargo binstall rutter`                                                |
| A build from crates.io                                         | `cargo install rutter --locked`                                        |
| A build from a clone of the default branch                     | `cargo install --path . --locked` in the clone                         |

A release archive holds the `rutter` binary and the skill. For Linux, each release has a glibc build, which needs glibc 2.35 or later, and a slower musl build, which operates on each distribution. `cargo binstall` installs the binary from the release archive for your platform.

To give your agents the skill that matches this binary, run `rutter skill install` in your project. [Install rutter](docs/install.md) tells you how to update rutter, how to remove it, and what to do if rutter does not build.

## Quick start

The repository contains invented session files in `fixtures/`. You can use them to try rutter without your own session files. From the root of a clone, build rutter and search the fixtures for the keyword "harbor":

```sh
cargo build --release
./target/release/rutter --root fixtures/sessions search --keyword harbor
```

rutter shows three hits. Each hit gives a time, a kind, a session id, an entry id, a score and a snippet. A kind is the type of text, for example user text or tool results. The output ends with the third hit and a summary:

```text
3. 2026-01-02T09:00:05.000Z  assistant  session bbbbbbbb-0000-4000-8000-000000000002  entry b5  score 0.33
    …sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward throug…

3 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.
Scope: 2 sessions; harness pi.
```

The summary tells you what rutter searched. It searched user and assistant text, and it read two session files. The `Not searched` line counts the matches in the kinds of text that the search did not include, for example tool results.

To read the messages around the third hit, give its session id and its entry id to `show`:

```sh
./target/release/rutter --root fixtures/sessions show bbbbbbbb-0000-4000-8000-000000000002 --around b5 --before 1 --after 1
```

`show` prints the full paragraph about the lighthouse, with one entry before it and one entry after it. A `>` shows the entry that you selected.

## Use rutter on your own session files

If you do not give `--root`, rutter reads the session store of your harness. You can use these commands in a project directory:

```sh
rutter search --keyword 'compaction threshold' --project .
rutter sessions --project . --limit 5
rutter show <SESSION_ID> --around <ENTRY_ID>
```

`--project .` selects only the sessions that started in the current directory. rutter does not search the session that operates it, so that an agent does not find its own prompt.

### Where rutter looks for sessions

`--harness` selects the harness that wrote the sessions: `pi`, `claude-code` or `codex`. If you do not give `--harness`, rutter gets the harness from the variable `AI_AGENT`, or `codex` from `CODEX_THREAD_ID`, which Codex sets. In a terminal without an agent, rutter uses `pi`.

For `--harness pi`, if you do not give `--root` or `--session-dir`, rutter uses the rules of pi. It tries `PI_CODING_AGENT_SESSION_DIR`, then `PI_CODING_AGENT_DIR`, then the store of the program that operates rutter. The default store is `~/.pi/agent/sessions`. [Default stores](docs/harnesses.md#default-stores) gives the full sequence. For `--harness claude-code`, the root is `~/.claude/projects`. For `--harness codex`, the root is the Codex home, `$CODEX_HOME` or `~/.codex`.

## Examples

```sh
# Search the sessions of this project for two keywords that must both occur
rutter search --keyword 'retry limit' --project .

# Search the tool calls and the tool results too
rutter search --keyword 'connection refused' --kinds all --project .

# Search only one day
rutter search --keyword deploy --since 2026-11-10 --until 2026-11-10

# Include the session files of sub-agents
rutter search --keyword 'contrast ratio' --project . --nested

# Show the five latest sessions of this project, then read the end of one session
rutter sessions --project . --limit 5
rutter show <SESSION_ID> --around <LAST_ENTRY_ID> --before 10 --after 0 --kinds user,assistant

# Read the session files of Claude Code, not the session files of pi
rutter --harness claude-code sessions --limit 5

# Read the session files of Codex
rutter --harness codex sessions --limit 5

# Read a directory that contains the session files directly
rutter --session-dir ~/agent-sessions search --keyword migration
```

A keyword search finds a block only if the block contains each keyword. A keyword can be a part of a word, in uppercase or lowercase. Use one to three rare keywords, because frequent words occur in almost all long messages. [Search past sessions](docs/search-history.md) gives more examples.

## Output for scripts and agents

To get one document and not plain text, add `--format json` or `--format toon` to a command. Each document starts with `schema_version`. It contains the session ids and the entry ids that a subsequent `show` command uses:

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
  project: null
  exclude_projects: []
  session: null
  since: null
  until: null
  nested: false
  active_excluded: false
```

In one measurement, TOON documents of hits and sessions were 26% to 34% smaller in tokens than JSON documents with indentation. [Command reference](docs/commands.md) gives each key.

## Use rutter from an agent

The pi package and the Claude Code plugin put `rutter` on the `PATH` of the agent, and they add a skill. The skill tells the agent when to search previous sessions, and when to examine a session for evidence. It also tells the agent how to select keywords, how to make a search wider, and how to read the messages around a hit.

Give your agent prompts such as:

- "Do you remember what we decided about the cache?"
- "Where did we leave off on this project?"
- "What did we do yesterday?"
- "When did the extension send each notification in this session?"

The agent gives you the data from the sessions that it finds. It tells you when the data comes from a previous session.

## How it works

For each query, rutter makes a list of the session files in scope. It reads the files line by line on all the processor cores and gets the text of each entry. rutter then normalizes the text, finds the blocks that contain each keyword, and ranks them with BM25. It keeps only the numbers for the blocks with a match, not the text of all the files. rutter keeps no cache, so a search also finds the session that an agent writes at this time.

In one measurement, a search of a full store of 584 sessions (700 MB) took approximately 0.3 seconds and used less than 70 MB of memory. [How rutter works](docs/design.md) tells the causes of this structure.

## Limits

At this time, rutter has these limits:

- It does not do phrase searches.
- One command reads the session files of one harness: pi, Claude Code or Codex.
- `show` prints the full text, tool output included. Thus a large window can be long.

## Documentation

| Page                                           | Use it to                                                                           |
| ---------------------------------------------- | ----------------------------------------------------------------------------------- |
| [Install rutter](docs/install.md)              | Install, update or remove rutter, and correct a build problem                       |
| [Search past sessions](docs/search-history.md) | Find a previous discussion, find the end of a session, and search other stores      |
| [Command reference](docs/commands.md)          | Find each command, option, kind of text and output format                           |
| [Session stores](docs/harnesses.md)            | Find how rutter finds and reads the sessions of each harness                        |
| [How rutter works](docs/design.md)             | Find how rutter reads the files directly, keeps no cache and filters for each query |
| [Contributing](docs/contributing.md)           | Build rutter, do the checks for a change, and find what CI checks                   |
| [Release rutter](docs/releasing.md)            | Make a release, as the maintainer                                                   |

## Contributing

To build rutter, use `cargo build`. To examine a change, use `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo nextest run`. GitHub Actions runs the same checks for each push and pull request. The tests do not read your session files. To try the pi package or the Claude Code plugin from a clone, use `pi -e .` or `claude --plugin-dir .` in the root of the repository. [Contributing](docs/contributing.md) gives more instructions.

## License

Copyright © 2026 Doug Stephen.

The rutter program, which is its source code, tests, fixtures, packaging and scripts, is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (AGPL-3.0-only). The documentation in `README.md` and `docs/`, and the agent skill in `skills/`, are licensed under the [Creative Commons Attribution 4.0 International License](LICENSE-DOCS) (CC BY 4.0).
