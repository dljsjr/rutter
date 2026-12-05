# rutter

> **rut·ter** /ˈrʌtər/ _noun_, historical
>
> A pilot's book of sailing directions, written from earlier voyages to plan the next one. From Middle French _routier_, from _route_.

rutter searches and reads the session history of coding agents. It works on the files that [pi](https://github.com/earendil-works/pi), Claude Code and the [Codex CLI](https://github.com/openai/codex) already write: every message, tool call and tool result of every session. And it reads them the way the model saw them: along the branch you kept, with tool output left out unless you ask for it, and with each compaction marked.

Each new session starts fresh, and compaction replaces the older part of a long session with a summary. The full record is still on your disk. With rutter installed, you can ask your agent "what did we decide about the retry limit?", and the agent runs a search like this one:

```console
$ rutter search --keyword 'retry limit backoff'
1. 2026-11-18T15:04:52.610Z  user  session 019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77  entry c41e09d3  score 1.79
    …ustomers would rather hear about a failure sooner. Make the retry limit 5 and cap the backoff at 5 minutes.

2. 2026-11-18T15:06:58.120Z  assistant  session 019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77  entry f2c8d7e3  score 1.57
    Done. The retry limit is now 5. Backoff doubles from 30 seconds and stops growing at 5 minutes, and a delivery that still fails after five retries goes to the d…

3. 2026-11-18T15:03:05.377Z  assistant  session 019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77  entry 7b2d4e81  score 1.29
    …one dead endpoint can hold a worker indefinitely. I'd set a retry limit of 8, with backoff that doubles from 30 seconds, and move a delivery to the dead-letter …

4. 2026-12-01T16:19:12.884Z  assistant  session 019ad3f0-81a4-7c22-b6e5-9f0a3d7c1e58  entry 6e3b9d42  score 1.21
    Probably. With a retry limit of 5 and backoff from 30 seconds, a delivery gives up after about 12 minutes, so an hour-long outage sends every delivery in that w…

4 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 0.
Scope: 2 sessions; harness pi.
```

Each word is a separate keyword. A hit is one block of text, such as a message or a tool result, that contains all of them, and the first hit here is the message where you made the decision. `Not searched` counts the matches in the kinds of text that the search skipped, such as thinking and tool output, so an empty result doesn't hide a discussion there; `--kinds all` searches those too. To read the conversation around a hit, give its session and entry to `show`:

```console
$ rutter show 019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77 --around c41e09d3 --before 2 --after 2 --kinds user,assistant
Session 019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77 around entry c41e09d3
Kinds: user, assistant.
  2026-11-18T15:02:41.902Z  entry 3f9a1c2e
    user
    Deliveries to slow endpoints keep piling up in the queue. What retry limit makes sense for our webhooks?

  2026-11-18T15:03:05.377Z  entry 7b2d4e81
    assistant
    Right now a failed delivery retries forever, every 30 seconds, so one dead endpoint can hold a worker indefinitely. I'd set a retry limit of 8, with backoff that doubles from 30 seconds, and move a delivery to the dead-letter queue after its last attempt.

> 2026-11-18T15:04:52.610Z  entry c41e09d3
    user
    8 is too many, customers would rather hear about a failure sooner. Make the retry limit 5 and cap the backoff at 5 minutes.

  2026-11-18T15:06:58.120Z  entry f2c8d7e3
    assistant
    Done. The retry limit is now 5. Backoff doubles from 30 seconds and stops growing at 5 minutes, and a delivery that still fails after five retries goes to the dead-letter queue. `cargo test delivery::retry` passes.

  2026-11-18T16:41:07.322Z  entry b7c3e1f9
    [Compaction: from here the model sees a summary in place of the entries before entry f2c8d7e3.]

  2026-11-18T16:41:30.118Z  entry 2a8d5f61
    user
    Now add a metric for dead-lettered deliveries.
```

The window left out an exchange that you abandoned with a rewind ("What if we never give up…?"), skipped the edit and the test run between your decision and the reply, and marked where a compaction replaced the older history with a summary.

I built rutter because memory files and notes, such as Claude Code's `MEMORY.md` or my own [Agent Journal](https://github.com/dljsjr/agent-journal), help but miss things. Going back to the whole conversation often turns up context that would otherwise have been lost. You can grep the session files yourself, but that gets clumsy as soon as you need to narrow the search: to what the user said (`--kinds user`), or to the failed calls of one tool (`tools --errors --tool bash`). RAG can work well, but it needs an embedding model, a chunking strategy that suits your sessions, and the machinery around them. rutter sits between the two.

## What sets rutter apart

- It reads a session as the model saw it. A `show` window follows the branch that led to its entry, stops at a fork and names each branch, and marks each compaction with the first entry that the model still saw in full.
- A window counts only the kinds of text that you select. `--kinds user,assistant --before 10` gives the ten nearest turns of the conversation, however much tool output lies between them.
- A search reports what it skipped. `Not searched` counts the matches in thinking, tool calls, tool results and extension messages, so an empty result doesn't pass for "never discussed".
- It finds failures inside a script even when the script finishes normally. `tools --errors` lists the failed scripts. Add `--inner` to see the individual calls that pi or Codex recorded, and use `--call` or `--result` to find one by its text.
- It keeps nothing. It reads the session files again for every query, never changes them, and makes no network connections. On my 16 GB M4 MacBook Air, a search of 700 MB of sessions takes about a third of a second.
- It's built for agents. Each command that reports results can print JSON or TOON, the binary carries the skill that matches it, and rutter leaves out the session that runs it, so an agent doesn't find its own question.

## Commands

| Command    | What it does                                                          |
| ---------- | --------------------------------------------------------------------- |
| `search`   | Finds the blocks of text that contain each keyword or match a pattern |
| `show`     | Shows the messages around one entry of a session                      |
| `sessions` | Lists the sessions, newest first, with the last entry of each one     |
| `tools`    | Lists the tool calls, newest first, and which of them failed          |
| `skill`    | Prints the agent skill that matches the binary, or installs it        |

## Install

rutter runs on macOS and Linux. Install the binary, then give your agents the [skill](skills/rutter/SKILL.md) that it carries, which tells them when and how to search:

```sh
cargo binstall rutter        # or: cargo install rutter --locked
rutter skill install --global --agent agents --agent claude-code
```

The second command writes the skill to `~/.agents/skills/rutter/`, where pi, Sandpiper, Codex, Cursor and Copilot read skills, and to `~/.claude/skills/rutter/` for Claude Code. Without Rust, install a release archive instead. [INSTALL.md](INSTALL.md) shows how, and covers updates and removal.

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

The agent chooses the commands, reads what they find, and tells you which session its answer comes from. By default, rutter leaves out the session that it runs in, so the agent doesn't find its own question. It reads that session when you ask about it.

## Use it from your shell

Inside an agent, rutter reads that agent's sessions. From a plain shell, it reads pi's sessions unless you name another harness, the agent program that wrote them: `--harness claude-code` or `--harness codex`. [Session stores](docs/harnesses.md) lists where each harness keeps its files.

```sh
# Sessions of this project that contain both keywords
rutter search --keyword 'retry limit' --project .

# Also search tool calls, tool results and thinking
rutter search --keyword 'connection refused' --kinds all --project .

# One day, sub-agent sessions included
rutter search --keyword deploy --since 2026-11-10 --until 2026-11-10 --nested

# Where did we leave off? List the latest sessions, then read one from its last entry
rutter sessions --project . --limit 5
rutter show <SESSION_ID> --around <LAST_ENTRY_ID> --before 10 --after 0 --kinds user,assistant

# Failed tool calls since a day, with their full output
rutter tools --errors --since 2026-11-10 --full

# Claude Code's sessions instead of pi's
rutter --harness claude-code sessions --limit 5
```

A keyword matches part of a word in any case, and a hit must contain every keyword. One to three rare keywords work best. `--regex` searches with a pattern instead. [Search past sessions](docs/search-history.md) has more examples.

## Output for scripts and agents

`--format json` and `--format toon` print one document instead of text. TOON is a compact form of JSON for language models. On rutter's documents, it used 26% to 34% fewer tokens than JSON. Each document starts with `schema_version` and holds the ids that a later `show` needs:

```console
$ rutter --format toon search --keyword 'retry limit backoff' --limit 1
schema_version: 1
hits[1]{session_id,entry_id,timestamp,kind,score,snippet}:
  019a97c2-5e1b-7d40-8f3a-2c6e9b1d4a77,c41e09d3,"2026-11-18T15:04:52.610Z",user,1.79,…ustomers would rather hear about a failure sooner. Make the retry limit 5 and cap the backoff at 5 minutes.
total: 4
searched[2]: user,assistant
…
```

The [command reference](docs/commands.md) describes every key.

## Limits

- There is no phrase search. A hit contains every keyword, in any order, so two common words can match far apart in a long block.
- One command reads one harness. If you use pi and Claude Code, search each one.
- rutter shows text only. It doesn't show token counts, model changes or images.
- `show` prints full text, tool output included, so a wide window can be long.

## See also

Other tools search the history of coding agents in other ways, such as with an index, semantic search or a graphical interface:

- [agentsview](https://github.com/kenn-io/agentsview): local session search, analytics and token statistics for many agents, with a web UI, a CLI and MCP.
- [cass](https://github.com/Dicklesworthstone/coding_agent_session_search): a TUI and CLI that index the histories of many agents, with lexical, semantic and hybrid search.
- [deja-vu](https://github.com/vshulcz/deja-vu): local memory over the session logs of many coding agents, with a CLI, a TUI, MCP and hooks.
- [episodic-memory](https://github.com/obra/episodic-memory): semantic search of past conversations, installable as a plugin.
- [claude-history](https://github.com/raine/claude-history): a history browser and search for Claude Code, Codex, pi and Oh My Pi.
- [smc](https://github.com/scalecode-solutions/smc-cli-cc): index-free search of Claude Code logs, with JSONL output.

## Documentation

| Page                                           | Use it to                                                         |
| ---------------------------------------------- | ----------------------------------------------------------------- |
| [Install rutter](INSTALL.md)                   | Install, update or remove rutter and its skill                    |
| [Search past sessions](docs/search-history.md) | Find a discussion, the end of a session, or failed tool calls     |
| [Command reference](docs/commands.md)          | Look up each command, option, kind of text and output format      |
| [Session stores](docs/harnesses.md)            | See where rutter finds the sessions of each harness               |
| [How rutter works](docs/design.md)             | Understand why rutter reads the files directly and keeps no cache |
| [Contributing](docs/contributing.md)           | Build rutter, run the checks and the tests, and see what CI runs  |
| [Release rutter](docs/releasing.md)            | Make a release, as the maintainer                                 |

## License

Copyright © 2026 Doug Stephen.

The program (source code, tests, fixtures, packaging and scripts) is licensed under the [GNU Affero General Public License, version 3 only](LICENSE). The documentation in `README.md` and `docs/`, and the agent skill in `skills/`, are licensed under [CC BY 4.0](LICENSE-DOCS).
