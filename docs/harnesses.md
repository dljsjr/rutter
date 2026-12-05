# Session stores

A harness is a program that writes session files. A session file is the JSONL record of one agent session. rutter reads three harnesses: `pi`, `claude-code` and `codex`, the Codex CLI of OpenAI. Every command and option works the same way for each harness. One command reads one harness.

## The harness

`--harness` names the harness. If you do not give it, rutter takes the harness from the environment variable `AI_AGENT`. pi and Claude Code set this variable for the commands that they run. Codex does not, but it sets `CODEX_THREAD_ID`:

| `AI_AGENT`                             | Harness                                                      |
| -------------------------------------- | ------------------------------------------------------------ |
| `pi` or `sandpiper`                    | `pi`                                                         |
| A value that starts with `claude-code` | `claude-code`                                                |
| A value that starts with `codex`       | `codex`                                                      |
| Empty or unset                         | `codex` if `CODEX_THREAD_ID` is set and not empty, else `pi` |
| Anything else                          | `pi`                                                         |

When pi or Claude Code runs inside another harness, `AI_AGENT` names the inner one. Codex passes the `AI_AGENT` of an outer harness to its own commands, so a Codex session that you started from a pi session counts as pi. In that case, give `--harness codex`. The `Scope` line always names the harness that rutter read.

## Sources

A source is where rutter finds session files. There are two types:

| Type              | Option                | Layout                                                                                                                   |
| ----------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| Root              | `--root <ROOT>`       | For pi and Claude Code, one folder for each working directory, with the session files inside it. For Codex, a Codex home |
| Session directory | `--session-dir <DIR>` | The session files directly in the directory                                                                              |

For pi and Claude Code, rutter reads the `.jsonl` files at that level. It reads the files below them only as [nested sessions](#nested-sessions). [Codex sessions](#codex-sessions) describes the Codex home. `--project` applies to a root only.

## Default stores

If you give neither `--root` nor `--session-dir`, the harness gives the source. The store of a harness is its default source.

For `pi`, rutter reads the first of these that applies:

1. `PI_CODING_AGENT_SESSION_DIR` as a session directory, if it is set and not empty. rutter reads it the same way as `--session-dir`.
2. `$PI_CODING_AGENT_DIR/sessions` as a root, if `PI_CODING_AGENT_DIR` is set and not empty.
3. `~/.sandpiper/agent/sessions` as a root, when `AI_AGENT` is `sandpiper`.
4. `~/.pi/agent/sessions` as a root.

In the two variables, `~` alone or a leading `~/` stands for the home directory. rutter uses all other values as they are. With source 1, `--project` is a usage error, as it is with `--session-dir`. Source 3 exists because Sandpiper is pi with its own configuration directory. Sandpiper sets neither variable for the commands of an agent.

For `claude-code`, the source is the root `~/.claude/projects`.

For `codex`, the source is the Codex home: `$CODEX_HOME` as a root, if it is set and not empty, otherwise `~/.codex`. `~` in `CODEX_HOME` stands for the home directory, as for pi.

## Projects and session ids

| Part       | `pi`                                                                                                 | `claude-code`                                                                     | `codex`                                                   |
| ---------- | ---------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | --------------------------------------------------------- |
| Project    | The folder: remove one leading `/`, replace `/`, `\` and `:` with `-`, and put `--` before and after | The folder: replace every character that is not an ASCII letter or digit with `-` | The working directory in the first line of the file       |
| Session id | The file name without `.jsonl`, after the first `_`, or all of it                                    | The file name without `.jsonl`                                                    | The file name without `rollout-<time>-` and the extension |

`/Users/me/proj-a` gives the folder `--Users-me-proj-a--` for `pi` and `-Users-me-proj-a` for `claude-code`. `--project` selects that one folder. Sessions that started in a subdirectory are in a different folder, and `--project` does not include them. A pattern, such as `/Users/me/proj-*`, becomes a folder pattern by the same rule, with `*` and `?` kept, and selects every folder that it matches. `--exclude-project` leaves folders out by the same rule.

Codex has no project folders. rutter reads the first line of each Codex file, which records the directory where the session started, and `--project` compares the path with that directory exactly. A pattern matches the directory as a glob, so `*` also matches `/`. A later change of directory in the session does not change its project.

## The active session

The active session is the session that rutter runs in. rutter leaves it out, so that an agent does not find its own questions. `--include-active` and `--session` turn this off. In a terminal without an agent, the variables in the next table are not set, and rutter leaves out no session.

| Harness       | The variables that name the active session                                                           |
| ------------- | ---------------------------------------------------------------------------------------------------- |
| `pi`          | `PI_SESSION_FILE` or `PI_SESSION_ID`, which pi's bash tool sets for every command that an agent runs |
| `claude-code` | `CLAUDE_CODE_SESSION_ID`                                                                             |
| `codex`       | `CODEX_THREAD_ID`, and `CODEX_SESSION_ID` for a sub-agent, which names its root                      |

A Codex rewind writes a new file for the same thread. For a Codex caller, rutter leaves out every file of the active thread.

| Caller              | Left out                                                                                                 |
| ------------------- | -------------------------------------------------------------------------------------------------------- |
| A top-level session | The session and its nested sessions                                                                      |
| A nested session    | The nested session and its parent session. rutter still searches the other nested sessions of the parent |

If the active session was one of the files and rutter left it out, the `Scope` line ends with `active session excluded`.

## Nested sessions

A sub-agent is an agent that another agent starts for one task. pi and Claude Code sub-agents write their transcripts below the session that started them. A sub-agent extension for pi can write `<SESSION>/subagents/<NAME>-<ID>.jsonl`, and Claude Code writes `<SESSION>/subagents/agent-<NAME>-<HASH>.jsonl`. Codex writes them beside the root session, as [Codex sessions](#codex-sessions) describes. `--nested` adds these nested sessions to `search`, `sessions` and `tools`.

For pi and Claude Code, rutter does not use the file layout of a specific extension. The directory of a session is next to the session file, with the name of the file without `.jsonl`. A nested session is any `.jsonl` file below that directory, at any depth, if its first line starts a session of the harness:

| Harness       | The first line is a JSON object with |
| ------------- | ------------------------------------ |
| `pi`          | `type` equal to `session`            |
| `claude-code` | a `sessionId` key                    |

The id of a nested session has three parts: the id of its parent, `/`, and its path below the directory of the parent without `.jsonl`. An example is `aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f`. `show` and `--session` take that id with or without `--nested`.

A Codex sub-agent's file names its root thread in its first line, so rutter reads that link. The id of a Codex nested session is the id of its root, `/`, and its own thread id.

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

## Codex sessions

### The Codex home

A Codex home holds two folders:

- `sessions/`, with one folder for each year, month and day. Each session is a file `rollout-<time>-<thread id>.jsonl` in the folder of the day when it started.
- `archived_sessions/`, with the sessions that Codex archived, directly in the folder.

rutter reads both folders. It reads a file only when its name starts with `rollout-` and ends with `.jsonl` or `.jsonl.zst`, and when its first line is a `session_meta` line. Codex keeps temporary files with other names in the same folders. Files from Codex versions before 0.32, from September 2025, have no `session_meta` line, so rutter does not read them.

Codex can compress a file that did not change for seven days to `.jsonl.zst`. rutter reads the compressed files. When the plain copy and the compressed copy of one file both exist, rutter reads the plain copy. When the same file is in `sessions/` and in `archived_sessions/`, rutter reads the copy in `sessions/`.

### Session ids, forks and rewinds

The session id of a Codex session is the thread id in its file name. Codex shows this id, and it sets `CODEX_THREAD_ID` to it.

A rewind, which Codex reports as "Conversation reverted to this point", writes a new file for the same thread: `rollout-<time>-<thread id>_<rollout id>.jsonl`. Its session id is `<thread id>_<rollout id>`. A fork starts a new thread with its own id. rutter reads each file as its own session. So `show` of a fork or a rewind starts where the new file starts. It does not follow the file back to the conversation before the fork. Older Codex versions copied the lines of the original thread into a fork, so a search finds that text in both files.

### Sub-agents

A Codex sub-agent writes its own file in the same folders as its root session. The first line of that file names the root thread. rutter reads it as a nested session of the root, with the id `<root id>/<thread id>`, and it follows the project of its root.

### What rutter reads

Codex writes one JSON line for each message, tool call, tool output and event. Newer Codex versions number the lines from 0. rutter uses that number as the entry id. In older files, the entry id is the line number, from 1. Each line that holds text or a mark is one entry, so `show` counts such lines.

rutter reads the conversation from the lines that the model saw:

| Kind             | Codex content                                                                                                                                |
| ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `user`           | The text that the user typed                                                                                                                 |
| `custom_message` | Text that Codex put into the conversation: AGENTS.md, the environment, hook output, the note after an interrupt, and messages between agents |
| `assistant`      | The text of the model's replies                                                                                                              |
| `thinking`       | The readable summary of the model's reasoning. Codex keeps the reasoning itself encrypted                                                    |
| `tool_call`      | The tool calls                                                                                                                               |
| `tool_result`    | The tool outputs                                                                                                                             |
| `error`          | The error of a request that stopped the agent. Codex writes it since version 0.147                                                           |

rutter does not read the system prompt, the tool list, token counts or settings, as for the other harnesses. A `compacted` line is a compaction, and `show` marks it.

### Tool calls in code mode

With the models that Codex offers to a ChatGPT login, the model runs every tool from a JavaScript script: one tool call named `exec`. The script runs shell commands, edits files and searches the web. rutter reads the script as the call and the output of the script as its result. The result is a failure when Codex recorded that a command or an edit in the script failed, or when the output starts with `Script failed`, which Codex writes when the script stops with an error. The failure text of each failed command follows the output of the script as one more block of the result. A shell command whose script handled its failure still counts, as a failed `bash` call counts in pi. Codex versions before 0.147 do not record the outcome of shell commands in a script, so rutter cannot mark them.

With `tools --inner`, rutter reads the individual completion records that Codex writes for shell commands, file changes, MCP calls and web searches. It shows the command array for a shell command and the recorded changes for a patch, not the patch input. It does not reconstruct missing calls from the script or its output. Older files without these completion records give no inner rows.

Codex does not write the parent call ID on a completion record. If the inner call's start time matches one script interval in the same turn, rutter links to that script and marks the link as inferred. This can work even when the completion record arrives late. Without a match, rutter shows the call without a parent link.

### Imported sessions

The Codex desktop app can import Claude Code sessions. It writes them as Codex files. Their text repeats the Claude Code session, their tool calls are text inside the assistant's replies, and every line has the time of the import. rutter reads them as ordinary Codex sessions.
