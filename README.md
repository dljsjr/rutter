# rutter

rutter helps your coding agent remember past discussions, decisions, and unfinished work. It searches the original session files that [pi](https://github.com/earendil-works/pi), Claude Code, and the [Codex CLI](https://github.com/openai/codex) already write.

> **rut·ter** /ˈrʌtər/ _noun_, historical
>
> A pilot's book of sailing directions, written from earlier voyages to plan the next one. From Middle French _routier_, from _route_.

Start with the project's notes, tasks, or docs. If they do not answer "What retry limit did we settle on for webhooks?", search by meaning:

```sh
rutter search --semantic 'What retry limit did we settle on for webhooks?' --project .
```

The first semantic search can [download the search model](INSTALL.md#use-semantic-search). Give a hit's session and entry ids to `show` to read the original conversation:

```sh
rutter show SESSION_ID --around ENTRY_ID --before 2 --after 2 --kinds user,assistant
```

If several hits look useful, give `show` one `--at SESSION_ID ENTRY_ID` pair per hit. It prints a separate window for each hit. See the [command reference](docs/commands.md#show) for the batch limits.

A hit is a lead, not an answer. If one message proposes eight retries and a later one confirms five, report five and point to that entry. To pick up unfinished work, use `sessions` to find where the last session ended, then open that entry with `show`.

## What sets rutter apart

- It reads a session as the model saw it. A `show` window follows the branch that led to its entry, stops at a fork and names each branch, and marks each compaction with the first entry that the model still saw in full.
- A window counts only the kinds of text that you select. `--kinds user,assistant --before 10` gives the ten nearest turns of the conversation, however much tool output lies between them.
- An exact search reports matches in kinds of text that it skipped. The `Not searched` line can point you to thinking, tool calls, tool results, and extension messages.
- It finds failures inside a script even when the script finishes normally. `tools --errors` lists the failed scripts. Add `--inner` to see the individual calls that pi or Codex recorded, and use `--call` or `--result` to find one by its text.
- It reads session files on every query, never changes them, and keeps no search index. If semantic search needs a download, it fetches only the model files. Your query and session text stay on your machine.
- It's built for agents. Each command that reports results can print JSON or TOON, the binary carries the skill that matches it, and rutter leaves out the session that runs it, so an agent doesn't find its own question.

## Commands

| Command    | What it does                                                      |
| ---------- | ----------------------------------------------------------------- |
| `search`   | Finds text by words, a Boolean expression, a pattern, or meaning  |
| `show`     | Shows the conversation around one or more entries                 |
| `sessions` | Lists the sessions, newest first, with the last entry of each one |
| `tools`    | Lists the tool calls, newest first, and which of them failed      |
| `skill`    | Prints the agent skill that matches the binary, or installs it    |

## Install

rutter runs on macOS and Linux. Install the binary, then give your agents the [skill](skills/rutter/SKILL.md) that it carries, which tells them when and how to search:

```sh
cargo binstall rutter        # or: cargo install rutter --locked
rutter skill install --global --agent agents --agent claude-code
```

The second command writes the skill to `~/.agents/skills/rutter/`, where pi, Sandpiper, Codex, Cursor and Copilot read skills, and to `~/.claude/skills/rutter/` for Claude Code. Without Rust, install a release archive instead. [INSTALL.md](INSTALL.md) covers release archives, [first use and offline setup for semantic search](INSTALL.md#use-semantic-search), updates, and removal.

Or let your agent do it. Paste this into it:

```text
Read https://raw.githubusercontent.com/dljsjr/rutter/main/INSTALL.md and set up rutter for me.
```

The agent follows the same steps, shows you each command, and asks before it installs anything.

## Ask your agent

Once rutter and its skill are installed, ask in your own words:

- "Do you remember what we decided about the cache?"
- "Where did we leave off on this project?"
- "What failed in yesterday's session, and why?"
- "When did the extension send each notification in this session?"

The agent uses current project records when they answer the question. Otherwise, it searches the sessions, opens the relevant entries, and cites the evidence. By default, rutter leaves out the session that it runs in, so the agent does not find its own question. It reads that session when you ask about it.

## Use it from your shell

Inside an agent, rutter reads that agent's sessions. From a plain shell, it reads pi's sessions unless you name another harness, the agent program that wrote them: `--harness claude-code` or `--harness codex`. [Session stores](docs/harnesses.md) lists where each harness keeps its files.

```sh
# Sessions of this project that contain both keywords
rutter search --keyword 'retry limit' --project .

# Either phrase, with the topic in the same block
rutter search --keyword-expr='("retry limit" OR "retry budget") AND webhooks' --project .

# Also search tool calls, tool results and thinking
rutter search --keyword 'connection refused' --kinds all --project .

# One day, sub-agent sessions included
rutter search --keyword deploy --since 2026-11-10 --until 2026-11-10 --nested

# Where did we leave off? List the latest sessions, then read one from its last entry
rutter sessions --project . --limit 5
rutter show SESSION_ID --around LAST_ENTRY_ID --before 10 --after 0 --kinds user,assistant

# Failed tool calls since a day, with their full output
rutter tools --errors --since 2026-11-10 --full

# Claude Code's sessions instead of pi's
rutter --harness claude-code sessions --limit 5
```

Choose exactly one query option:

- `--keyword` finds blocks that contain every term, in any order or case. A term also matches inside a longer word. Start with one to three distinctive terms.
- `--keyword-expr` searches for keywords and phrases with alternatives, requirements, and exclusions. A quoted phrase matches contiguous text after the same normalization as `--keyword`.
- `--regex` matches a pattern against the original text. For example, `--regex='RUTTER-\d+'` finds task keys.
- `--semantic` ranks blocks by similarity to a question or description. It is the only mode that needs a model.

[Search past sessions](docs/search-history.md) has more examples.

## Output for scripts and agents

`--format json` and `--format toon` print one document instead of text. TOON is a compact form of JSON for language models. On rutter's documents, it used 26% to 34% fewer tokens than JSON. Each document starts with `schema_version` and holds the ids that a later `show` needs. This example uses the sample sessions in the repository and shows the start of the document:

```console
$ rutter --harness pi --root fixtures/sessions --format toon search --keyword harbor --limit 1
schema_version: 1
hits[1]{session_id,entry_id,timestamp,kind,score,snippet}:
  aaaaaaaa-0000-4000-8000-000000000001,a13,"2026-01-02T09:00:03.000Z",user,2.08,Twin harbor signal.
total: 3
searched[2]: user,assistant
…
```

The [command reference](docs/commands.md) describes every key.

## Limits

- rutter can only read the session files you still have. It does not keep a separate archive, recover deleted logs, sync history between machines, or save memory facts.
- One command reads one harness. If you use pi and Claude Code, search each one.
- rutter shows text only. It doesn't show token counts, model changes or images.
- `show` prints full text, tool output included, so a wide window can be long.

## See also

Other tools search coding-agent history with features such as saved indexes or graphical interfaces:

- [agentsview](https://github.com/kenn-io/agentsview): local session search, analytics and token statistics for many agents, with a web UI, a CLI and MCP.
- [cass](https://github.com/Dicklesworthstone/coding_agent_session_search): a TUI and CLI that index the histories of many agents, with lexical, semantic and hybrid search.
- [deja-vu](https://github.com/vshulcz/deja-vu): local memory over the session logs of many coding agents, with a CLI, a TUI, MCP and hooks.
- [episodic-memory](https://github.com/obra/episodic-memory): semantic search of past conversations, installable as a plugin.
- [claude-history](https://github.com/raine/claude-history): a history browser and search for Claude Code, Codex, pi and Oh My Pi.
- [smc](https://github.com/scalecode-solutions/smc-cli-cc): index-free search of Claude Code logs, with JSONL output.

## Documentation

| Page                                           | Use it to                                                        |
| ---------------------------------------------- | ---------------------------------------------------------------- |
| [Install rutter](INSTALL.md)                   | Install, update or remove rutter and its skill                   |
| [Search past sessions](docs/search-history.md) | Find a discussion, the end of a session, or failed tool calls    |
| [Command reference](docs/commands.md)          | Look up each command, option, kind of text and output format     |
| [Session stores](docs/harnesses.md)            | See where rutter finds the sessions of each harness              |
| [How rutter works](docs/design.md)             | Understand why rutter reads session files directly               |
| [Contributing](docs/contributing.md)           | Build rutter, run the checks and the tests, and see what CI runs |
| [Release rutter](docs/releasing.md)            | Make a release, as the maintainer                                |

## License

Copyright © 2026 Doug Stephen.

The program (source code, tests, fixtures, packaging and scripts) is licensed under the [GNU Affero General Public License, version 3 only](LICENSE). The documentation in `README.md` and `docs/`, and the agent skill in `skills/`, are licensed under [CC BY 4.0](LICENSE-DOCS).
