# Search past sessions

Use the original session files to recall a decision, resume work, or inspect what happened. The [command reference](commands.md) lists every option.

Run the examples in the project directory that the sessions belong to. A harness is the agent program that writes the sessions, such as pi or Claude Code. Its store is the directory where it keeps its session files. By default, rutter reads the store of the harness that runs it. Choose another harness with `--harness`. [Session stores](harnesses.md) tells you which store that is.

## Recall a discussion

1. Read the project's notes, tasks, or docs first. If they answer the question, use them. Search the sessions if you need the original wording or the reason for a decision.
2. Choose one query option. If you do not know the original words, ask about one thing with `--semantic`:

   ```sh
   rutter search --semantic='How long can a conversation get before we start summarizing it?' --project .
   ```

   If you remember distinctive terms, use `--keyword` instead:

   ```sh
   rutter search --keyword='compaction threshold' --project .
   ```

   A keyword hit is one block of text that contains every term, in any order and in any case. A term also matches inside a longer word, so `ask` matches `task`.

   If you know alternate wordings or need a phrase with context, use `--keyword-expr`:

   ```sh
   rutter search --keyword-expr='("compaction threshold" OR "context limit") AND tokens' --project .
   ```

   This finds either phrase with `tokens` in the same block. The words of a phrase must be next to each other, with the same spacing after normalization. To exclude matches that contain `fixture`, add `AND NOT fixture` inside the single quotes. See [Boolean expressions](commands.md#boolean-expressions) for the full syntax.

   If you know a pattern rather than words, [use `--regex`](#find-a-pattern). Keep the `=` before each query so a value that starts with `-` does not become an option. If the topic can belong to another project, leave out `--project .`.

3. Read the hits. Each hit gives a session id and an entry id. An entry is one item of a session, such as a message or a tool result. A semantic score measures similarity, not whether the entry answers the question. If you need more candidates, increase `--limit`.
4. Open the conversation around a promising hit. Replace `SESSION_ID` and `ENTRY_ID` with the ids from that hit:

   ```sh
   rutter show SESSION_ID --around ENTRY_ID --before 3 --after 3
   ```

   If several hits from the same store look useful, open them together. Give one `--at` pair for each hit:

   ```sh
   rutter show --at SESSION_ID ENTRY_ID --at OTHER_SESSION_ID OTHER_ENTRY_ID --before 3 --after 3
   ```

   The context counts and kind filters apply to every window. If a hit is a question, increase `--after` to reach the answer. If the hits need different counts or filters, open them separately. Look for later corrections before you report a decision. Cite the entry that confirms the decision, not an earlier proposal.

If a keyword or regex search finds no useful hit, read the `Not searched` line. A kind is a type of text, such as user text or assistant text. The line counts matches in kinds outside the selection, such as thinking and tool output. Semantic search does not score those kinds. To include all six conversation kinds, add `--kinds all`.

Only semantic search needs a model. For first use or offline setup, see [Use semantic search](../INSTALL.md#use-semantic-search).

## Find where a session ended

If the project's notes or tasks do not show where work stopped, open the end of the last session.

1. List the latest sessions of the project:

   ```sh
   rutter sessions --project . --limit 5
   ```

   Each row gives the time of the last activity, the session id and the id of the last entry. It also gives the start of the first user message.

2. Open the end of the session that you chose:

   ```sh
   rutter show SESSION_ID --around LAST_ENTRY_ID --before 10 --after 0 --kinds user,assistant
   ```

   The last entries of a session are often tool calls and results. `--kinds user,assistant` leaves them out and counts only the turns of the conversation, so ten entries reach back to the last messages from the user.

The transcript shows the state of the work at its last entry. Before you treat work as still in progress, look at the repository.

## See what happened on one day

Give the same day to `--since` and `--until`:

```sh
rutter sessions --project . --since 2026-11-10 --until 2026-11-10
```

The rows then describe that day only. The counts, the last activity and the last entry come from the entries of that day. A day is a day in your time zone. rutter does not accept a relative time such as `7d`. To get the date of seven days ago, use `date -v-7d +%F` on macOS or `date -d '7 days ago' +%F` on Linux.

To see a period across all projects without the test runs that agents start in temporary directories, leave out `/private`, where macOS keeps them. A project that has more than one checkout, such as `~/git/app` and `~/git/app-review`, takes a pattern:

```sh
rutter sessions --since 2026-11-13 --exclude-project '/private/*' --limit 200
rutter sessions --project '~/git/app*' --since 2026-11-13
```

## Search tool output, thinking and other kinds

By default, a search includes user text and assistant text. `--kinds` replaces that selection, and `--exclude` removes kinds from it:

```sh
rutter search --keyword 'connection refused' --kinds tool_result
rutter search --keyword 'connection refused' --kinds user,assistant,tool_call
rutter search --keyword 'connection refused' --kinds all --exclude thinking
```

To add a kind to the default, list the default kinds too, as in the second command.

## Find a pattern

If you know the form of an error code, task key, or other text, use `--regex` to match a pattern:

```sh
rutter search --regex='error\[E\d{4}\]' --kinds tool_result
rutter search --regex='RUTTER-\d+' --project . --limit 5
```

The pattern matches the original text and ignores case by default. The newest match comes first, and the hits have no score. A pattern that can match empty text, such as `x*`, is an error. Use `x+` instead.

## Find failed tool calls

To list the tool calls that failed, use `tools --errors`:

```sh
rutter tools --errors --project . --since 2026-11-19
rutter tools --errors --project . --since 2026-11-19 --full --limit 5 > failures.txt
```

Each call shows its tool, its arguments, and the start and end of its result, with the entry of the call and the entry of its result. `--full` prints the complete arguments and result. A failure is what the harness marked: the `bash` tool of pi marks every command that exits with a status other than zero. A script call, such as pi's `codemode` or Codex's `exec`, fails when a call inside it failed, and `--full` prints the failure text of that call after the output of the script. A command piped into `tail`, or an error that a tool reports inside a successful result, is not marked.

To find the calls that hit an error message, marked or not, match the result and leave out `--errors`. `--call` matches the tool name and arguments:

```sh
rutter tools --result 'working copy is stale' --since 2026-11-13
rutter tools --tool bash --call '\bjj\b' --result 'working copy is stale' --since 2026-11-13
```

To find the specific call inside a script, add `--inner`. This command finds failed shell commands inside Codex scripts, even if the script did not print their output:

```sh
rutter --harness codex tools --inner --tool exec_command --errors --result='No such file' --full
```

For pi scripts, match the same message against the recorded failure text. Pi does not record inner output. If a row shows a parent entry, use it with `show --around` to read the script in context.

## Find failed requests

A request to the model can fail, for example because of a rate limit or a network error. To list the failed requests that stopped the agent, search the `error` kind:

```sh
rutter search --regex='.' --kinds error --since 2026-11-13
```

The snippet of each hit is the error message. To see what came before and after a failed request, give its entry id to `show`. `show` prints the error by default. A failed request that the harness retried by itself is not in the list.

## Search sub-agent transcripts

A sub-agent is an agent that another agent starts for one task. pi and Claude Code sub-agents write their transcripts below the session that started them, and Codex sub-agents name their root session. These transcripts are nested sessions. To search them, add `--nested`. You can also add it to `sessions` to list them:

```sh
rutter search --keyword 'contrast ratio' --project . --nested
rutter sessions --project . --nested --limit 8
```

A nested session has an id such as `aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f`, or `<root thread id>/<thread id>` for Codex. Give that id to `show` or to `--session`.

## Search another harness's sessions

Name the harness with `--harness`:

```sh
rutter --harness claude-code sessions --project . --limit 5
rutter --harness claude-code search --keyword 'compaction threshold'
rutter --harness codex search --keyword 'compaction threshold'
rutter --harness pi search --keyword 'compaction threshold'
```

In Claude Code, rutter reads the store of Claude Code by default, and in Codex the store of Codex. To read the sessions of pi there, use `--harness pi`. One command reads one harness.

## Search a directory of session files

Some configurations keep the session files directly in one directory. The `--session-dir` option of pi writes them this way. To read such a directory, give it to `--session-dir`:

```sh
rutter --session-dir ~/agent-sessions search --keyword 'compaction threshold'
rutter --session-dir ~/agent-sessions sessions --limit 5
```

`--session-dir` works with every command. You cannot use it with `--root` or with `--project`.

## Search your own session

The active session is the session that rutter runs in. By default, rutter leaves out the active session and the sessions nested under it. To include it, add `--include-active`:

```sh
rutter search --keyword 'compaction threshold' --include-active
```

`--session` with the id of the active session also reads it. pi gives that id in `PI_SESSION_ID`, and Claude Code gives it in `CLAUDE_CODE_SESSION_ID`:

```sh
rutter search --regex='notification' --kinds custom_message --session "$PI_SESSION_ID"
```

The rutter commands that you run in a session, and their output, are part of that session. With `--include-active`, a search can match its own command.

## Use the results in a script

`--format json` and `--format toon` print one document instead of text. To process JSON, pipe it into a tool such as `jq`:

```sh
rutter --format json sessions --project . --limit 5 | jq -r '.sessions[].session_id'
```

TOON is a compact form of JSON for language models. [Output formats](commands.md#output-formats) lists the keys of each document.
