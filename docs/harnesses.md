# Session stores

A harness is a program that writes session files. A session file is the JSONL record of one agent session. rutter reads two harnesses, `pi` and `claude-code`. Every command and option works the same way for the two harnesses. One command reads one harness.

## The harness

`--harness` names the harness. If you do not give it, rutter takes the harness from the environment variable `AI_AGENT`. A harness sets this variable for the commands that it runs:

| `AI_AGENT`                             | Harness       |
| -------------------------------------- | ------------- |
| `pi` or `sandpiper`                    | `pi`          |
| A value that starts with `claude-code` | `claude-code` |
| Anything else, empty or unset          | `pi`          |

When one harness runs inside another, `AI_AGENT` names the inner one. The `Scope` line always names the harness that rutter read.

## Sources

A source is where rutter finds session files. There are two types:

| Type              | Option                | Layout                                                                  |
| ----------------- | --------------------- | ----------------------------------------------------------------------- |
| Root              | `--root <ROOT>`       | One folder for each working directory, with the session files inside it |
| Session directory | `--session-dir <DIR>` | The session files directly in the directory                             |

rutter reads the `.jsonl` files at that level. It reads the files below them only as [nested sessions](#nested-sessions). `--project` applies to a root only.

## Default stores

If you give neither `--root` nor `--session-dir`, the harness gives the source. The store of a harness is its default source.

For `pi`, rutter reads the first of these that applies:

1. `PI_CODING_AGENT_SESSION_DIR` as a session directory, if it is set and not empty. rutter reads it the same way as `--session-dir`.
2. `$PI_CODING_AGENT_DIR/sessions` as a root, if `PI_CODING_AGENT_DIR` is set and not empty.
3. `~/.sandpiper/agent/sessions` as a root, when `AI_AGENT` is `sandpiper`.
4. `~/.pi/agent/sessions` as a root.

In the two variables, `~` alone or a leading `~/` stands for the home directory. rutter uses all other values as they are. With source 1, `--project` is a usage error, as it is with `--session-dir`. Source 3 exists because Sandpiper is pi with its own configuration directory. Sandpiper sets neither variable for the commands of an agent.

For `claude-code`, the source is the root `~/.claude/projects`.

## Projects and session ids

| Part           | `pi`                                                                                     | `claude-code`                                                         |
| -------------- | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Project folder | Remove one leading `/`, replace `/`, `\` and `:` with `-`, and put `--` before and after | Replace every character that is not an ASCII letter or digit with `-` |
| Session id     | The file name without `.jsonl`, after the first `_`, or all of it                        | The file name without `.jsonl`                                        |

`/Users/me/proj-a` gives the folder `--Users-me-proj-a--` for `pi` and `-Users-me-proj-a` for `claude-code`. `--project` selects that one folder. Sessions that started in a subdirectory are in a different folder, and `--project` does not include them. A pattern, such as `/Users/me/proj-*`, becomes a folder pattern by the same rule, with `*` and `?` kept, and selects every folder that it matches. `--exclude-project` leaves folders out by the same rule.

## The active session

The active session is the session that rutter runs in. rutter leaves it out, so that an agent does not find its own questions. `--include-active` and `--session` turn this off. In a terminal without an agent, the variables in the next table are not set, and rutter leaves out no session.

| Harness       | The variables that name the active session                                                           |
| ------------- | ---------------------------------------------------------------------------------------------------- |
| `pi`          | `PI_SESSION_FILE` or `PI_SESSION_ID`, which pi's bash tool sets for every command that an agent runs |
| `claude-code` | `CLAUDE_CODE_SESSION_ID`                                                                             |

| Caller              | Left out                                                                                                 |
| ------------------- | -------------------------------------------------------------------------------------------------------- |
| A top-level session | The session and its nested sessions                                                                      |
| A nested session    | The nested session and its parent session. rutter still searches the other nested sessions of the parent |

If the active session was one of the files and rutter left it out, the `Scope` line ends with `active session excluded`.

## Nested sessions

A sub-agent is an agent that another agent starts for one task. Sub-agents write their transcripts below the session that started them. A sub-agent extension for pi can write `<SESSION>/subagents/<NAME>-<ID>.jsonl`, and Claude Code writes `<SESSION>/subagents/agent-<NAME>-<HASH>.jsonl`. `--nested` adds these nested sessions to `search`, `sessions` and `tools`.

rutter does not use the file layout of a specific extension. The directory of a session is next to the session file, with the name of the file without `.jsonl`. A nested session is any `.jsonl` file below that directory, at any depth, if its first line starts a session of the harness:

| Harness       | The first line is a JSON object with |
| ------------- | ------------------------------------ |
| `pi`          | `type` equal to `session`            |
| `claude-code` | a `sessionId` key                    |

The id of a nested session has three parts: the id of its parent, `/`, and its path below the directory of the parent without `.jsonl`. An example is `aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f`. `show` and `--session` take that id with or without `--nested`.

A nested session follows its parent. `--project` includes the nested sessions of the sessions of the project. `--session` with a top-level id includes the nested sessions of that session. When rutter looks for nested sessions, it does not follow symbolic links to directories.

## Claude Code sessions

rutter reads Claude Code sessions into the same kinds as pi sessions:

- Tool results are `tool_result`, although Claude Code stores them in user entries.
- Text that Claude Code itself put into the conversation is `custom_message`.
- A message that you sent while the assistant worked is `user`.
- The text of a reply that Claude Code marks as an API error is `error`, not `assistant`, because Claude Code wrote it and the model did not.

Claude Code writes one line for each part of a reply. rutter joins the lines of one reply into one entry. It joins the results of the tool calls of that reply into the next entry. An entry id is the `uuid` of the first line of the entry.

`show` stops at an entry that has two entries after it. Such an entry comes from one of these events:

- A rewind or an edited prompt.
- A failed request next to its retry.
- Text that Claude Code put in next to another message.

A program that runs Claude Code for its own sessions, such as a pi extension that uses Claude Code as its model, also writes sessions to the store of Claude Code. These sessions repeat what the program's own sessions hold. rutter does not know which program wrote a Claude Code session, so it treats such copies as ordinary sessions. An agent in a pi session that runs through Claude Code can find its own conversation in the Claude Code store.
