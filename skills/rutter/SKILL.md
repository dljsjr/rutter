---
name: rutter
description: Searches and reads past coding-agent sessions (pi and Claude Code transcripts) with the rutter CLI, to recall earlier discussions, decisions, corrections and unfinished work. Use when the user asks "do you remember", "what did we decide", "where did we leave off", "what did we do yesterday", "what have I been working on" or "find the session where", refers to a conversation that is not in the current context, or when the project's notes, tasks and docs lack the detail or rationale you need. Not for the current conversation, for writing memories, or for reading project notes or a task board.
---

# rutter

rutter searches the session files of coding agents on every query and never changes them. The rutter package puts the `rutter` command on `PATH` and builds it at session start. If `rutter` says that it is not built yet, show the user its message instead of building or installing anything yourself. If `rutter` rejects an option that this skill shows, the `rutter` on `PATH` is older than this skill: tell the user, with the path that `command -v rutter` prints and the version that `rutter --version` prints, and do not work around it.

For decisions, use the project's notes, tasks and docs first, such as a journal, a task board or what its `AGENTS.md` points to. When they answer the question, answer from them and stop. For where work stopped, step 1 of [Find where a session ended](#find-where-a-session-ended) compares the notes with the sessions. Use rutter for what they lack, such as the user's own words, the rationale or a rejected option, or when the user asks for the past conversation itself. They rarely record tool output, so for errors, commands and their results go straight to rutter.

## Pick the workflow

| Request                                                                            | Workflow                                                  |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------- |
| "Do you remember…", "what did we decide about X", "find where"                     | [Recall a discussion](#recall-a-discussion)               |
| "Where did we leave off", "what did we do yesterday" in a project                  | [Find where a session ended](#find-where-a-session-ended) |
| An error code, a task key, an id or a path, but not its words                      | [Find a pattern](#find-a-pattern)                         |
| "What have I been working on", yesterday across projects, "how often did X happen" | [Summarize a period](#summarize-a-period)                 |

## Recall a discussion

1. Choose one to three rare, distinctive words from the request. A hit must contain every word, in any order, as a case-insensitive substring of one block. It is not a phrase search: a long message can hold common words far apart, and a word also matches inside longer words, so `ask` matches `task` and `asked`. Keep the `=` in `--keyword=`: without it, a word that starts with `-`, such as an option name, is read as an option.
2. Search:

   ```sh
   rutter --format toon search --keyword='WORDS' --project .
   ```

   `.` is the current directory: when you are not in the project, give its path. Leave out `--project` when the topic may belong to another project, or when the user asks about all sessions.

3. Read `hits`, best first. Each hit has a `session_id`, an `entry_id`, a timestamp and a snippet. `total` counts every match. When it is larger than the number of hits, raise `--limit`, which defaults to 20.
4. If no hit fits, read `not_searched`. It counts matches in the kinds that the search left out: `thinking`, `tool_call`, `tool_result` and `custom_message`. Search them with `--kinds all`, which keeps `user` and `assistant`, or list every kind you want, as in `--kinds user,assistant,tool_call`. `--kinds` sets the whole list: `--kinds tool_call` alone searches tool calls only. `--exclude` removes kinds from the list, as in `--kinds all --exclude thinking`. Otherwise try other words, add `--nested` when the work may have happened in a sub-agent, or drop `--project`.
5. Open the context of the best hit:

   ```sh
   rutter show SESSION_ID --around ENTRY_ID --before 3 --after 3
   ```

   Widen the side that matters: a hit on a question needs more `--after` to reach the answer. Add `--kinds user,assistant` when only the discussion matters, so tool output does not fill the window. Keep `show` as plain text when you read it yourself: for this command, text is smaller than TOON or JSON. Use `--format json` when a script reads it.

## Find a pattern

Use a regular expression when you know the form of the text but not its words.

1. Search with `--regex` in place of `--keyword`. Keep the `=`, as for `--keyword=`:

   ```sh
   rutter --format toon search --regex='error\[E\d{4}\]' --kinds tool_result --project .
   ```

   Add `--nested` when the work may have run in sub-agents: implementers' tool output lives in their transcripts, so a search without it can miss most matches.

2. The pattern matches the text as written and ignores case unless it starts with `(?-i)`. It must not match empty text: write `x+`, not `x*`. `\n` matches a line break, `.` does not unless the pattern starts with `(?s)`, and `^` and `$` match at the ends of the whole block unless it starts with `(?m)`. Hits come newest first, and `score` is null.
3. Open a hit with `show`, as in step 5 of [Recall a discussion](#recall-a-discussion). `--before 0 --after 0` prints only the hit's entry, with its full text.
4. When the question needs every match, such as a count or a list of errors, follow [Summarize a period](#summarize-a-period).

## Find where a session ended

1. List the latest sessions of the project:

   ```sh
   rutter --format toon sessions --project . --limit 5
   ```

   Rows are newest first. Each has `last_activity`, `cwd`, `name`, `first_user_snippet` and `last_entry_id`. If the list is empty, repeat it with the other `--harness`: the project may live in the other store. When the project's notes have an entry later than the newest `last_activity`, answer from the notes and stop. When they are older, read the end of the session too, and keep the notes for the wider picture. Output times are UTC: convert before you compare them with local times in the notes.

2. Open the end of the chosen session as conversation only:

   ```sh
   rutter show SESSION_ID --around LAST_ENTRY_ID --before 10 --after 0 --kinds user,assistant
   ```

   `--kinds user,assistant` leaves out tool calls, tool results and thinking, and counts only the turns of the conversation, so ten entries reach the last things the user said. If they do not, raise `--before`. Ten turns cover the last thread of a long session: for the rest, use the notes or a larger `--before`. The closing report is usually one of the last `assistant` blocks, but short acknowledgements can follow it. A last entry with no conversation text, such as one after a question to the user, can mean that the session waits for an answer. To see what the agent ran at the end, open the same window without `--kinds`, as in [Read a large window](#read-a-large-window).

3. Before you report work as still in progress, check the repository, the tasks or the project's notes. The transcript shows what was true at its last entry. When the repository has commits newer than every session, another session may have worked on the project from another directory: search without `--project`, for example for the project's name. When `last_activity` is only minutes old, the session may still be running in another agent: say so. To see which of its sub-agents are still running, list them with `sessions --session SESSION_ID --nested`.

For "what did we do yesterday", add `--since DAY --until DAY` with that day's date. The counts and the last entry then describe that day only.

## Summarize a period

Use this for activity over days, in one project with `--project` or across projects, or for a count of events.

1. List the sessions of the period, with sub-agents when they matter. Compare `total` with the number of rows, and raise `--limit` until they agree:

   ```sh
   rutter --format json sessions --since DAY --until DAY --nested --limit 500 > sessions.json
   ```

   Leave out `--project` for all projects. Say which range you used for words such as "last week". Days are local, but output times are UTC, so evening work shows on the next UTC date. Repeat the listing with the other `--harness` when the user may also work there, because one command reads one store. In a sub-agent, add `--include-active`, or your parent's session is missing; it also brings back your own session, which you then leave out.

2. Tell the user's sessions from automated ones. A nested id, with a `/`, is a sub-agent. A session with one or two user messages in a temporary directory is usually a test run. In Claude Code's store, a session named after a pi session, such as `<HARNESS>:<PI-SESSION-ID>` or `<HARNESS> — <AGENT>`, is a copy of pi work: label it as such, and count it once, from the pi store.
3. Read what you need with scripts on `--format json` output. Search hits carry only a snippet: read a hit's full text with `show --around ENTRY_ID --before 0 --after 0`. To read a whole session, show its last entry with a large `--before`, such as `--before 100000`, and add `--kinds user,assistant` for the conversation only. `show --format json` gives `kinds` and `entries`, each entry with `id`, `timestamp` and `blocks` of `kind` and `text`.
4. Before you count, read each hit: a hit is a block, and a block that only quotes the text, such as a note, a skill or an earlier search, matches too. Hits carry no `cwd`. To place a hit, use its session's `cwd` from `sessions`, or its parent's for a sub-agent, the part of its id before `/`. A `cwd` is where a session ran, which is not always the project: an agent can work on several projects from its own workspace.

## Read a large window

`show` prints complete text. Without `--kinds`, `--before` and `--after` count every entry with text, tool calls and results included, and thinking and tool output can make a window long. Save a long window to a file, then find the conversation in it: each block starts with a line that holds only its kind, indented by four spaces.

```sh
end=$(mktemp) && rutter show SESSION_ID --around ENTRY_ID --before 60 --after 0 > "$end" && grep -n -A1 -E '^    (user|assistant)$' "$end"
```

`--kinds` and `--exclude` take the kind names of `search`. `--exclude thinking` keeps the tool calls and results but leaves out thinking.

## Narrow the scope

`search` and `sessions` take the same scope options:

| Option             | Effect                                                                                                                                                                                                                                                                                                                                        |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--project PATH`   | Sessions that started in exactly that directory, not in its subdirectories. `.` is the current directory                                                                                                                                                                                                                                      |
| `--session ID`     | One session, by its complete id                                                                                                                                                                                                                                                                                                               |
| `--since TIME`     | Entries at or after that time                                                                                                                                                                                                                                                                                                                 |
| `--until TIME`     | Entries before that time                                                                                                                                                                                                                                                                                                                      |
| `--include-active` | Also search the session you are running in, which is left out by default. `active_excluded` in `scope` says whether it was among the files read. Your own rutter commands and their output are in that session, so they can match. In a sub-agent, your own transcript and your parent's session are left out, and sibling sub-agents stay in |
| `--nested`         | Also read sub-agent transcripts and other session files nested under each selected session. They follow their parent's project, even when a sub-agent ran in another directory. A nested session's id is its parent's id, `/`, and a path                                                                                                     |

`scope.sessions` counts the session files read, before the time range applies, so it can be larger than the number of sessions that `sessions` lists. Output times are UTC. TIME is a local day, `YYYY-MM-DD`, or a timestamp with `Z` or an offset. There is no relative form such as `7d`: compute the day with `date`, for example `date -v-7d +%F` on macOS or `date -d '7 days ago' +%F` on Linux. A day in `--until` includes that day, so the same day in both options covers exactly that day.

## Other session stores

- Some setups keep session files directly in one directory, such as `~/agent-sessions`. Name it with `--session-dir DIR`. It works with all three commands, but not with `--project`.
- `--harness claude-code` reads Claude Code's history in `~/.claude/projects`. Without `--harness`, rutter reads the store of the harness that runs it, which it learns from `AI_AGENT`. Inside Claude Code it therefore reads Claude Code's store. Pass `--harness pi` there to read pi sessions.
- `--harness pi` reads the first of: the session directory in `PI_CODING_AGENT_SESSION_DIR`, `$PI_CODING_AGENT_DIR/sessions`, `~/.sandpiper/agent/sessions` when `AI_AGENT` is `sandpiper`, and `~/.pi/agent/sessions`. If rutter finds no sessions where the user expects them, name the store with `--root` or `--session-dir`.
- `--root DIR` names another root with one folder for each working directory.
- A pi session that runs through a Claude Code provider can leave a copy in Claude Code's store: see step 2 of [Summarize a period](#summarize-a-period).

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
