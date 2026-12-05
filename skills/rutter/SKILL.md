---
name: rutter
description: Searches and reads coding-agent session transcripts (pi, Claude Code and Codex JSONL files) with the rutter CLI, to recall earlier discussions, decisions and unfinished work, and to inspect what happened in a session, the current one included, such as the commands that ran, their output and errors, and the messages that a harness or an extension injected. Use when the user asks "do you remember", "what did we decide", "where did we leave off", "what have I been working on" or "find the session where", refers to a conversation that is not in the current context, when the project's notes lack the rationale you need, when the evidence for a question or a bug is in a session transcript, or before you write a script that parses session JSONL. Not for writing memories, or for reading project notes or a task board.
---

# rutter

rutter searches the session files of coding agents on every query and never changes them. The user installs the `rutter` command, and `rutter skill install` copies this skill from it. If `rutter` is not on `PATH`, tell the user, and offer to set it up by following https://raw.githubusercontent.com/dljsjr/rutter/main/INSTALL.md. Install nothing until the user agrees. If `rutter` rejects an option that this skill shows, this skill does not match the `rutter` on `PATH`: run `rutter skill` to read the skill that matches the installed binary, and follow it, and tell the user that `rutter skill install` updates the installed copy. If `rutter skill` fails too, tell the user, and do not work around it.

rutter has two uses:

- **Recall**: what was said, decided or left unfinished. Use the project's notes, tasks and docs first, such as a journal, a task board or what its `AGENTS.md` points to. When they answer the question and agree, answer from them and stop. Use rutter for what they lack, such as the user's own words, the rationale or a rejected option, or when the user asks for the past conversation itself. Do not search for what is already in your context.
- **Inspection**: what happened in a session, such as the commands that ran and their results, errors, or when an injected message arrived. Notes rarely record these, so go straight to rutter, also for the session you are running in.

Harness details, such as stores, session ids, file formats and copies, are in [pi](references/pi.md), which covers Sandpiper, [Claude Code](references/claude-code.md) and [Codex](references/codex.md). When a step points to the harness reference, read the one for each harness involved.

## Pick the workflow

| Request                                                                            | Workflow                                                  |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------- |
| "Do you remember…", "what did we decide about X", "find where"                     | [Recall a discussion](#recall-a-discussion)               |
| "Where did we leave off", "what did we do yesterday" in a project                  | [Find where a session ended](#find-where-a-session-ended) |
| An error code, a task key, an id or a path, but not its words                      | [Find a pattern](#find-a-pattern)                         |
| What happened in a session, this one or another: injected messages, what ran, when | [Inspect a session](#inspect-a-session)                   |
| "What failed", a failed command, "how often did this error happen"                 | [Find what failed](#find-what-failed)                     |
| "What have I been working on", yesterday across projects, "how often did X happen" | [Summarize a period](#summarize-a-period)                 |

## Rules for every command

- **Values with `=`.** Write `--keyword='WORDS'`, `--regex='PATTERN'`, `--result='PATTERN'`: without the `=`, a value that starts with `-` is read as an option.
- **Formats.** Use `--format toon` for lists that you read and `--format json` for scripts. For `show`, plain text is the smallest form when you read it yourself.
- **Totals.** Every list reports `total`, the count before `--limit`. When it is larger than the rows printed, raise `--limit`. When you need only the count, `--limit 1` keeps the output to one row.
- **Where to look.** One command reads one store, and sub-agent transcripts only with `--nested`. When a search finds less than you expect, add `--nested`, repeat it with each other `--harness` that the user runs, and drop `--project`, in that order. In a sub-agent, add `--include-active`, or your parent's session is left out with your own.
- **Time.** `--since` and `--until` take a local day, `YYYY-MM-DD`, or a timestamp with an offset, and the same day in both covers that day. There is no relative form such as `7d`: compute the day with `date -v-7d +%F` on macOS or `date -d '7 days ago' +%F` on Linux. Output times are UTC, so convert them before you compare them with local times, and say which range you used for words such as "last week". `show` has no time range: filter its entries by `timestamp` when the window must stay inside a period.
- **Long output.** Write large output to a file and search it there, rather than printing it into your context: `--full`, wide `show` windows, a period's sessions.
- **Read before you count.** A match is one block of text, and a block that only quotes the words, such as a note, a skill or an earlier search, yours included, matches too.

`--regex`, `--call` and `--result` take regular expressions with one set of rules. A pattern matches the text as written and ignores case unless it starts with `(?-i)`. It must not match empty text: write `x+`, not `x*`. `\n` matches a line break, `.` does not unless the pattern starts with `(?s)`, and `^` and `$` match at the ends of the whole block unless it starts with `(?m)`. There is no look-around and no backreference. Regex results come newest first, without a score.

## Recall a discussion

1. Choose one to three rare, distinctive words from the request. A hit is one block that contains every word, in any order, as a case-insensitive substring. It is not a phrase search: a long block can hold common words far apart, and a word matches inside longer words, so `ask` matches `task`.
2. Search:

   ```sh
   rutter --format toon search --keyword='WORDS' --project .
   ```

   `.` is the current directory: when you are not in the project, give its path. Leave out `--project` when the topic may belong to another project.

3. Read `hits`, best first. Each hit has a `session_id`, an `entry_id`, a timestamp and a snippet.
4. If no hit fits, read `not_searched`: the matches in the kinds that the search left out, `thinking`, `tool_call`, `tool_result` and `custom_message`. `--kinds` sets the whole list, such as `--kinds all` or `--kinds user,assistant,tool_call`, and `--exclude` removes kinds from it. Otherwise try other words, or look further as the rules say.
5. Open the context of the best hit:

   ```sh
   rutter show SESSION_ID --around ENTRY_ID --before 3 --after 3
   ```

   Widen the side that matters: a hit on a question needs more `--after` to reach the answer. Add `--kinds user,assistant` when only the discussion matters: the window then counts only those turns, so tool output does not fill it.

## Find a pattern

When you know the form of the text but not its words, such as an error code, a task key or a path, search with `--regex` in place of `--keyword`:

```sh
rutter --format toon search --regex='error\[E\d{4}\]' --kinds tool_result --project . --nested
```

Implementers' tool output lives in their transcripts, so `--nested` matters for work that sub-agents did. Open a hit as in step 5 of [Recall a discussion](#recall-a-discussion); `--before 0 --after 0` prints only its entry, in full. For tool calls that failed, follow [Find what failed](#find-what-failed).

## Find what failed

`tools` lists tool calls, newest first. Each call has `call_id`, `tool`, its `outcome`, the `entry_id` of the call, the `result_entry_id`, and two snippets: `arguments`, the start of the arguments, and `result`, the start and end of the result, over all of its blocks. The outcome is `ok`, `error`, or `none` when no result with text came back, because the run stopped or the result was an image. `--full` prints the arguments and the result in full.

1. List the calls that the harness marked as failed. `by_tool` counts them for each tool:

   ```sh
   rutter --format toon tools --errors --project . --since DAY --until DAY
   ```

2. List the failed requests to the model that stopped the agent, such as a rate limit or a network error. Each hit's snippet is the error message. A failed request that the harness retried by itself, and a reply that the user aborted, are not errors:

   ```sh
   rutter --format toon search --regex='.' --kinds error --project . --since DAY --until DAY
   ```

3. Read the mark as the status that the tool reported, not as a verdict. A marked failure can be expected, such as a `grep` that found nothing or a test meant to fail. A real failure can be unmarked: a pipeline or a list of commands reports the status of its last command, and an error can sit inside a successful result or in a harness notification, a `custom_message`. Read each result before you call a failure a problem, and say what the marks cannot show.
4. To find calls by what they did, match their text instead of the mark. `--result` matches a result block, and `--call` the call text: the tool name, a space and the arguments as JSON. Given together, both must match. `--tool` selects tools by a name pattern, where `*` and `?` are wildcards and case is ignored:

   ```sh
   rutter --format toon tools --tool bash --call='\bcargo\b' --result='error\[E\d+\]' --since DAY --nested --limit 500
   ```

   When the question is about individual calls inside a script, add `--inner`. It lists only inner calls, with the same filters. If the arguments are unavailable, `--call` matches only the tool name. Try `--result` to match recorded output or failure text.

   If `result` is `null`, say that the transcript does not show what the inner call printed. Do not infer that from the outer script's output. If the row has a `parent`, use its `entry_id` with `show --around`. Say when the link is `inferred`. Use the harness reference for what the transcript records.

   A result can hold only part of a command's output, so match a part of the message that survives, or several parts. Count events, not calls: one result can report several, and a retry can repeat one that an earlier call reported.

5. For an open question such as "what went wrong", write every call of the period with `--full --format json` to a file, and search the results with your own patterns. Sorted by session and time, the file also shows what followed each failure.
6. To read around one call, use `show SESSION_ID --around RESULT_ENTRY_ID --before 0 --after 3 --kinds assistant,tool_call,tool_result,error` for what the agent did next, such as a retry or a fix, and `--around ENTRY_ID --before 3 --after 0 --kinds user,assistant,tool_call` for what led to it. Parallel calls share one entry: tell them apart by `call_id`, and in `show` by the `tool_call` block whose text starts with the call's arguments.

For a count across projects or over a period, also follow [Summarize a period](#summarize-a-period).

## Inspect a session

Use this when the evidence for a question or a bug is in a transcript.

1. Name the session with `--session`, which reads it even when you are running in it. For your own session's id, see the harness reference. Otherwise find the id with `sessions` or a search.
2. Find the entries with a regex on a fixed part of their text, such as a tag or a field name that each one contains:

   ```sh
   rutter --format toon search --regex='PATTERN' --kinds custom_message --session SESSION_ID --limit 500
   ```

   A message that the harness or an extension adds to the conversation, such as a notification, is a `custom_message`. For commands, use `rutter tools --session SESSION_ID`. Results come newest first: for a timeline, read them in reverse.

3. Read each hit with the entries around it, such as the user message that it came with and what the agent did next:

   ```sh
   rutter show SESSION_ID --around ENTRY_ID --before 2 --after 1 --kinds user,assistant,custom_message,error
   ```

4. A `show` window marks each compaction and branch summary that it passes. From a compaction on, the model saw a summary in place of the entries before the entry that its mark names. When an agent seems to have lost something that it was told, look for a mark between the two. A failed request that stopped the agent shows as an `error` block when the selection includes `error`, as the default does.
5. Otherwise rutter shows text only. It does not show the text of a summary, entries that are not messages, such as model changes and the state that extensions store, fields other than text, such as a reply's stop reason or token usage, or an entry without text, such as a reply that was aborted before it wrote anything, which a `show` window skips without a mark. When the question needs these, read the session file with a script, using the entry ids that rutter found. The harness reference describes the file.

## Find where a session ended

1. List the latest sessions of the project:

   ```sh
   rutter --format toon sessions --project . --limit 5
   ```

   Rows are newest first. Each has `started`, `last_activity`, `cwd`, `name`, `user_messages`, `assistant_messages`, `first_user_snippet` and `last_entry_id`. Compare the project's notes with the newest `last_activity`: when the notes are later, answer from them and stop. When they are older, read the end of the session too, and keep the notes for the wider picture.

2. Open the end of the chosen session as conversation only:

   ```sh
   rutter show SESSION_ID --around LAST_ENTRY_ID --before 10 --after 0 --kinds user,assistant
   ```

   Ten turns usually reach the last things the user said; if they do not, raise `--before`. The closing report is usually one of the last `assistant` blocks. A last entry without conversation text can mean that the session waits for an answer to a question. Without `--kinds`, the window also shows what the agent ran at the end.

3. Before you report work as still in progress, check the repository, the tasks or the notes: the transcript shows what was true at its last entry. When the repository has commits newer than every session, another session may have worked on the project from another directory: search without `--project`, for example for the project's name. When `last_activity` is minutes old, the session may still be running: say so, and list its sub-agents with `sessions --session SESSION_ID --nested`.

For "what did we do yesterday", add `--since DAY --until DAY`: the counts and the last entry then describe that day.

## Summarize a period

Use this for activity over days, in one project or across projects, or for a count of events. For what happened, read each active project's notes first, such as its journal: they are dated and far smaller than the sessions. Use the sessions to find which projects were active, and to check the user's own decisions.

1. List the sessions of the period:

   ```sh
   rutter --format json sessions --since DAY --until DAY --nested --exclude-project '/private/*' --limit 500 > sessions.json
   ```

   Leave out `--project` for all projects. A project with several checkouts takes a pattern, such as `--project '~/git/app*'`. Leave out the folders where automation runs with `--exclude-project`: temporary directories, which are under `/private` on macOS and `/tmp` on Linux, and any workspace kept for tests. In a sub-agent, your parent's session is left out with your own: add `--include-active` when the period includes your parent's work, and drop the rows of your own session; the harness reference gives its id.

2. Decide which sessions are the user's from their first user message and name, not from their counts: `user_messages` and `assistant_messages` count entries, which can include harness traffic; see the harness reference. A sub-agent has a `/` in its id. Test runs and smoke tests show as batches with the same `first_user_snippet` or an automated name.
3. Count copies once. A store can hold copies of sessions that another harness ran, and a copy's `tools` rows have the same `call_id` values as the original's. Count each session once, from the harness that ran it, unless the copy is the only record; the harness reference shows how to recognize copies. The same session id in two project folders is also one session, copied with its history: count it once, and give `show` the folder of one copy with `--session-dir`.
4. Read with scripts on JSON. For a long period, read the `--kinds user` turns first, then the last `assistant` reports of each project's newest session. To read a whole session, show its last entry with `--before 100000`. `show --format json` gives `entries`, each with `id`, `timestamp` and `blocks` of `kind` and `text`.
5. Place what you count by its session's `cwd`, or by its parent's for a sub-agent, the part of its id before `/`: search hits and `tools` calls carry no `cwd`. A `cwd` is where a session ran, not always the project: an agent can work on several projects from its own workspace, and a tool call's own `cd` names where its command ran.

## Narrow the scope

`search`, `sessions` and `tools` take the same scope options:

| Option                   | Effect                                                                                                                                                                                                            |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--project PATH`         | Sessions that started in exactly that directory, not in its subdirectories. `.` is the current directory. With `*` or `?` it is a pattern over the project folders, where `*` also matches across `/`             |
| `--exclude-project PATH` | Leave out the sessions of that directory or pattern, with their sub-agents. Give it more than once for several                                                                                                    |
| `--session ID`           | One session, by its complete id                                                                                                                                                                                   |
| `--since TIME`           | Entries at or after that time                                                                                                                                                                                     |
| `--until TIME`           | Entries before that time; a day includes that day                                                                                                                                                                 |
| `--include-active`       | Also read the session you are running in, which is left out by default; your own rutter commands can then match. In a sub-agent, your own transcript and your parent's session are left out, and siblings stay in |
| `--nested`               | Also read sub-agent transcripts nested under each selected session. They follow their parent's project, even when a sub-agent ran in another directory. A nested id is its parent's id, `/`, and a path           |

`scope` in each document repeats the options, and `scope.sessions` counts the session files read, before the time range applies.

## Other session stores

- Without `--harness`, rutter reads the store of the harness that runs it, which it learns from `AI_AGENT`, or from `CODEX_THREAD_ID` in Codex. `--harness pi`, `--harness claude-code` or `--harness codex` names another. If rutter finds no sessions where the user expects them, name the store with `--root` or `--session-dir`.
- `--root DIR` names a root with one folder for each working directory. `--session-dir DIR` names a directory that holds session files directly, such as `~/agent-sessions`; it works with every command, but not with `--project` or `--exclude-project`.

The global options `--format`, `--harness`, `--root` and `--session-dir` can come before or after the command.

## Limits

- No phrase search.
- At a fork, `show` stops and prints `Stopped at fork ENTRY. Continuations: ID, ID.` To follow one branch, run `show` again with `--around` set to a continuation id.
- rutter shows text only: see step 5 of [Inspect a session](#inspect-a-session).

## Answer from what you found

- Say which session the information came from, and give its date when that matters.
- Say what you searched, such as this project only or all sessions, when it affects confidence.
- Summarize decisions, user corrections, open questions and next actions. Quote only short passages, and paste raw transcript only when the user asks for it.
