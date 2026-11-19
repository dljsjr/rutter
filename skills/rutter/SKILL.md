---
name: rutter
description: Searches and reads past coding-agent sessions (pi and Claude Code transcripts) with the rutter CLI, to recall earlier discussions, decisions, corrections and unfinished work. Use when the user asks "do you remember", "what did we decide", "where did we leave off", "what did we do yesterday" or "find the session where", refers to a conversation that is not in the current context, or when the journal, tasks and docs lack the detail or rationale you need. Not for the current conversation, for writing memories, or for reading the journal or task board.
---

# rutter

rutter searches the session files of coding agents on every query and never changes them. The rutter package puts the `rutter` command on `PATH` and builds it at session start. If `rutter` says that it is not built yet, show the user its message instead of building or installing anything yourself. If `rutter` rejects an option that this skill shows, the `rutter` on `PATH` is older than this skill: tell the user, with the path that `command -v rutter` prints, and do not work around it.

Use the journal, tasks and docs first. When they answer the question, answer from them and stop. Use rutter for what they lack, such as the user's own words, the rationale or a rejected option, or when the user asks for the past conversation itself.

## Pick the workflow

| Request                                                        | Workflow                                                  |
| -------------------------------------------------------------- | --------------------------------------------------------- |
| "Do you remember…", "what did we decide about X", "find where" | [Recall a discussion](#recall-a-discussion)               |
| "Where did we leave off", "what did we do yesterday"           | [Find where a session ended](#find-where-a-session-ended) |
| An error code, a task key, an id or a path, but not its words  | [Find a pattern](#find-a-pattern)                         |

## Recall a discussion

1. Choose one to three rare, distinctive words from the request. A hit must contain every word, in any order, as a case-insensitive substring of one block. It is not a phrase search: a long message can hold common words far apart, and a word also matches inside longer words, so `ask` matches `task` and `asked`. Keep the `=` in `--keyword=`: without it, a word that starts with `-`, such as an option name, is read as an option.
2. Search:

   ```sh
   rutter --format toon search --keyword='WORDS' --project .
   ```

   Leave out `--project .` when the topic may belong to another project, or when the user asks about all sessions.

3. Read `hits`, best first. Each hit has a `session_id`, an `entry_id`, a timestamp and a snippet. `total` counts every match. When it is larger than the number of hits, raise `--limit`, which defaults to 20.
4. If no hit fits, read `not_searched`. It counts matches in the kinds that the search left out: `thinking`, `tool_call`, `tool_result` and `custom_message`. Search them with `--kinds all`, which keeps `user` and `assistant`, or list every kind you want, as in `--kinds user,assistant,tool_call`. `--kinds` sets the whole list: `--kinds tool_call` alone searches tool calls only. `--exclude` removes kinds from the list, as in `--kinds all --exclude thinking`. Otherwise try other words, add `--nested` when the work may have happened in a sub-agent, or drop `--project`.
5. Open the context of the best hit:

   ```sh
   rutter show SESSION_ID --around ENTRY_ID --before 3 --after 3
   ```

   Widen the side that matters: a hit on a question needs more `--after` to reach the answer. Keep `show` as plain text: for this command, text is smaller than TOON or JSON.

## Find a pattern

Use a regular expression when you know the form of the text but not its words.

1. Search with `--regex` in place of `--keyword`. Keep the `=`, as for `--keyword=`:

   ```sh
   rutter --format toon search --regex='error\[E\d{4}\]' --kinds tool_result --project .
   ```

2. The pattern matches the text as written and ignores case unless it starts with `(?-i)`. It must not match empty text: write `x+`, not `x*`. Hits come newest first, and `score` is null.
3. Open a hit with `show`, as in step 5 of [Recall a discussion](#recall-a-discussion).

## Find where a session ended

1. List the latest sessions of the project:

   ```sh
   rutter --format toon sessions --project . --limit 5
   ```

   Rows are newest first. Each has `last_activity`, `cwd`, `name`, `first_user_snippet` and `last_entry_id`.

2. Open the end of the chosen session:

   ```sh
   rutter show SESSION_ID --around LAST_ENTRY_ID --before 30 --after 0 > /tmp/rutter-end.txt
   ```

   The last entries of a session are often tool calls and results, so a short window can miss the last thing the user said.

3. Before you report work as still in progress, check the repository, the tasks or the journal. The transcript shows what was true at its last entry. When `last_activity` is only minutes old, the session may still be running in another agent: say so.

For "what did we do yesterday", add `--since DAY --until DAY` with that day's date. The counts and the last entry then describe that day only.

## Read a large window

`show` prints complete text, and `--before` and `--after` count every entry with text, tool calls and results included. Thinking and tool output can make a window long. Save a long window to a file, then find the conversation in it: each block starts with a line that holds only its kind, indented by four spaces.

```sh
grep -n -A1 -E '^    (user|assistant)$' /tmp/rutter-end.txt
```

`show` has no option to leave kinds out.

## Narrow the scope

`search` and `sessions` take the same scope options:

| Option             | Effect                                                                                                                                                                                                                            |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--project PATH`   | Sessions that started in exactly that directory, not in its subdirectories. `.` is the current directory                                                                                                                          |
| `--session ID`     | One session, by its complete id                                                                                                                                                                                                   |
| `--since TIME`     | Entries at or after that time                                                                                                                                                                                                     |
| `--until TIME`     | Entries before that time                                                                                                                                                                                                          |
| `--include-active` | Also search the session you are running in, which is left out by default. `active_excluded` in `scope` says whether it was among the files read. Your own rutter commands and their output are in that session, so they can match |
| `--nested`         | Also read sub-agent transcripts and other session files nested under each selected session. A nested session's id is its parent's id, `/`, and a path                                                                             |

Output times are UTC. TIME is a local day, `YYYY-MM-DD`, or a timestamp with `Z` or an offset. There is no relative form such as `7d`: compute the day with `date`, for example `date -v-7d +%F` on macOS or `date -d '7 days ago' +%F` on Linux. The same day in both options covers exactly that day.

## Other session stores

- Some setups keep session files directly in one directory, such as `~/agent-sessions`. Name it with `--session-dir DIR`. It works with all three commands, but not with `--project`.
- `--harness claude-code` reads Claude Code's history in `~/.claude/projects`. Without `--harness`, rutter reads the store of the harness that runs it, which it learns from `AI_AGENT`. Inside Claude Code it therefore reads Claude Code's store. Pass `--harness pi` there to read pi sessions.
- `--harness pi` reads the first of: the session directory in `PI_CODING_AGENT_SESSION_DIR`, `$PI_CODING_AGENT_DIR/sessions`, `~/.sandpiper/agent/sessions` when `AI_AGENT` is `sandpiper`, and `~/.pi/agent/sessions`. If rutter finds no sessions where the user expects them, name the store with `--root` or `--session-dir`.
- `--root DIR` names another root with one folder for each working directory.

The global options `--format`, `--harness`, `--root` and `--session-dir` can come before or after the command.

## Limits

- No phrase search.
- Sub-agent transcripts are searched only with `--nested`.
- At a fork, `show` stops and prints `Stopped at fork ENTRY. Continuations: ID, ID.` To follow one branch, run `show` again with `--around` set to a continuation id.
- One command reads one harness.

## Answer from what you found

- Say that the information came from a previous session, and give its date when that matters.
- Say what you searched, such as this project only or all sessions, when it affects confidence.
- Summarize decisions, user corrections, open questions and next actions. Quote only short passages, and paste raw transcript only when the user asks for it.
