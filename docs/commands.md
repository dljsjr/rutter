# Command reference

```text
rutter [GLOBAL OPTIONS] <COMMAND> [OPTIONS]
```

| Command    | Purpose                                                                      |
| ---------- | ---------------------------------------------------------------------------- |
| `search`   | Find blocks by words, a Boolean expression, a pattern, or meaning            |
| `show`     | Print the complete conversation around one or more entries                   |
| `sessions` | List the sessions in scope, newest first, with the entry where each one ends |
| `tools`    | List the tool calls in scope, newest first, with the outcome of each call    |
| `skill`    | Print the agent skill that matches the binary, or install it                 |

`rutter --help` and `rutter <COMMAND> --help` print a one-line description of every command and option.

## Global options

Global options can come before or after the command.

| Option                        | Effect                                                                                                                                                        |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--format <FORMAT>`           | `text` (the default), `json` or `toon`. See [Output formats](#output-formats)                                                                                 |
| `--harness <HARNESS>`         | The program that wrote the sessions: `pi`, `claude-code` or `codex`. Default: the harness of the caller, from `AI_AGENT` or `CODEX_THREAD_ID`, otherwise `pi` |
| `--root <ROOT>`               | A root with one folder of sessions for each working directory, or for Codex a Codex home. Default: the store of the harness                                   |
| `--session-dir <SESSION_DIR>` | A directory that holds session files directly, such as a folder of Codex rollouts. You cannot use it with `--root` or `--project`                             |
| `--version`, `-V`             | Print the version of rutter and exit                                                                                                                          |

[Session stores](harnesses.md) describes the harnesses, their default stores and the two types of source. The store of a harness is the directory where it keeps its session files.

## search

```text
rutter search (--keyword <WORDS> | --keyword-expr <EXPR> | --regex <PATTERN> | --semantic <QUERY>) [--kinds <KINDS>] [--exclude <KINDS>] [--limit <N>] [SCOPE OPTIONS]
```

| Option                  | Effect                                                                                                  |
| ----------------------- | ------------------------------------------------------------------------------------------------------- |
| `--keyword <WORDS>`     | Whitespace-separated terms that must all occur in one block                                             |
| `--keyword-expr <EXPR>` | A Boolean expression of terms and phrases that each block must satisfy                                  |
| `--regex <PATTERN>`     | A regular expression that the text of a block must match                                                |
| `--semantic <QUERY>`    | A question or description in natural language                                                           |
| `--kinds <KINDS>`       | The kinds to search, in place of the default `user,assistant`. `all` selects the six conversation kinds |
| `--exclude <KINDS>`     | Kinds to remove from the selection                                                                      |
| `--limit <N>`           | The maximum number of hits to print. Default 20. Must be positive                                       |

Give exactly one query option. Use `--keyword` or `--keyword-expr` for keyword search, `--regex` for a pattern, or `--semantic` for meaning. All options take the same [scope options](#scope-options), kind filters, `--limit`, and output formats.

`--kinds` and `--exclude` take comma-separated lists. You can give each of the two options more than one time.

### Matching and ranking

A block is one part of an entry, such as the text of a message or one tool call. With `--keyword`, all terms must occur in the same block, in any order. It treats `AND`, `OR`, and `NOT` as literal terms.

With `--keyword-expr`, a block must satisfy the full [Boolean expression](#boolean-expressions). It cannot match across messages or tool results. Both keyword options compare substrings, so a term can match inside a longer word. Both apply Unicode NFKC normalization and lowercase the query literals and block text before comparing them. This makes compatible forms of a character match, regardless of case.

BM25, a standard ranking method for text search, ranks both keyword and Boolean hits. It weighs how often the terms occur against the length of the block.

A Boolean term or phrase is positive if it occurs under zero or an even number of `NOT` operators. BM25 scores each distinct normalized positive term or phrase that the block contains. It contributes even if its branch is not needed for the block to match. A phrase counts as one term. If the block contains no positive term or phrase, the score is zero.

With `--regex`, a block matches when the pattern matches its text. The pattern ignores case. To make it match case, start it with `(?-i)`. rutter does not normalize the text for a regex, so the pattern sees the text as the session file holds it. The syntax is that of the Rust `regex` crate. A pattern that can match empty text, such as `x*` or `^`, is an error. Use `x+` instead of `x*`. A regex search takes time in proportion to the size of the text, whatever the pattern.

Regex hits are not ranked. They come newest first, and they have no score.

With `--semantic`, the model turns the query and each selected block into a vector, a list of numbers. rutter scores each selected block by cosine similarity to the query. Cosine similarity measures how closely the two vectors point in the same direction. The highest scores come first. A score does not establish that a block answers the question.

Only `--semantic` needs the Blink-8M model. By default, rutter downloads and verifies the pinned files only when the cache has no verified model. It prints download status on standard error. It never sends query or session text over the network. It does not switch modes if the model cannot load. `RUTTER_BLINK_MODEL_DIR` selects a verified local copy with no network access. See [Use semantic search](../INSTALL.md#use-semantic-search) for cache paths and setup.

This example searches the sample pi sessions in the repository. Open entry `b5` in the results to read about the lighthouse:

```sh
rutter --harness pi --root fixtures/sessions search \
  --semantic 'Which landmark can the keeper climb to look out over the coast?' --limit 3
rutter --harness pi --root fixtures/sessions show \
  bbbbbbbb-0000-4000-8000-000000000002 --around b5 --before 0 --after 0
```

### Boolean expressions

- Use `NOT` for exclusion, `AND` to require both sides, and `OR` to accept either side. `NOT` binds first, then `AND`, then `OR`. Use parentheses to change the order. Write `AND` explicitly between conditions that must both match.
- rutter splits a Boolean expression into tokens before it normalizes the text. Outside quotes, whitespace, parentheses, and double quotes end a term. Only unquoted tokens spelled exactly `AND`, `OR`, and `NOT` are operators.
- Use double quotes for a nonempty phrase, for an operator as text, or for text with literal parentheses, such as `"parse()"`. Inside quotes, `\"` matches a literal quote and `\\` matches a literal backslash. No other escapes are supported. A phrase matches contiguous text, including its punctuation and whitespace after normalization.
- An expression can have up to 256 tokens. Each term, quoted phrase, operator, and parenthesis counts as one token. Parentheses and `NOT` share a limit of 32 nested levels. An empty or invalid expression is a usage error with a byte position.

For example, the expression below matches a block that contains either `rate limit` as a phrase or `quota`, but does not contain `fixture`:

```sh
rutter search --keyword-expr='("rate limit" OR quota) AND NOT fixture'
```

### Content kinds

A kind is a type of text in a session. There are six conversation kinds:

| Kind             | Text searched                                      | Default |
| ---------------- | -------------------------------------------------- | ------- |
| `user`           | User message text                                  | Yes     |
| `assistant`      | Visible assistant text                             | Yes     |
| `thinking`       | Readable assistant thinking                        | No      |
| `tool_call`      | Tool names and arguments                           | No      |
| `tool_result`    | Tool result text                                   | No      |
| `custom_message` | Messages that extensions put into the conversation | No      |

One more kind, `error`, holds the error message of a failed request that stopped the agent. A search reads it only when you name it, for example with `--kinds error` or `--kinds all,error`. `all` does not include it, and the `Not searched` line of an exact search does not count it. An exact search of `error` alone prints no `Not searched` line, because it does not ask about the conversation. `--regex='.'` matches every block, so this command lists the failed requests of a period, newest first:

```sh
rutter search --regex='.' --kinds error --since 2026-11-13
```

A failed request that the harness retried by itself is not an error. pi records each failed attempt as a reply and then tries again. An attempt gives an `error` block only when no other reply follows it before the next user message. A reply that the user aborted is not an error either. Claude Code tries again before it records anything, so each reply that it marks as an API error stopped the agent.

rutter does not search stored extension state, system prompts, compaction summaries, branch summaries, images or encrypted thinking.

### Text output

Each hit gives its rank, timestamp, kind, session id, entry id, and score, followed by a snippet. A regex hit has no score. Give the session id and entry id to `show` to open the source entry. After the hits, an exact search can print these lines:

```text
3 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.
Scope: 2 sessions; harness pi.
```

- The first line counts the matches. If `--limit` makes the list shorter, the line starts with `Showing <N> of`.
- `Not searched` counts the matching blocks in the conversation kinds that are not in the selection. For `--keyword-expr`, a block counts only if it satisfies the full expression. If the search includes all six kinds, rutter does not print this line.
- `Scope` tells you what rutter read. See [The Scope line](#the-scope-line).

Semantic search prints `scored candidates` instead of `matches`. That count includes every scored block, before `--limit`. rutter does not print a `Not searched` line because it does not score blocks outside the selected kinds.

## show

```text
rutter show <SESSION_ID> --around <ENTRY_ID> [--before <N>] [--after <N>] [--kinds <KINDS>] [--exclude <KINDS>]
rutter show --at <SESSION_ID> <ENTRY_ID> [--at <SESSION_ID> <ENTRY_ID>]... [--before <N>] [--after <N>] [--kinds <KINDS>] [--exclude <KINDS>]
```

| Option                         | Effect                                                                                                        |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| `<SESSION_ID>`                 | For one window, the complete session id from a search hit or a session row                                    |
| `--around <ENTRY_ID>`          | For one window, the entry to center the window on. Requires the positional session id                         |
| `--at <SESSION_ID> <ENTRY_ID>` | One pair per window in a batch. Give one to 16 pairs. Do not use with the positional session id or `--around` |
| `--before <N>`                 | Entries with a selected kind to print before the anchor. Default 5                                            |
| `--after <N>`                  | Entries with a selected kind to print after the anchor. Default 5                                             |
| `--kinds <KINDS>`              | The kinds to print, in place of the default of every kind. `all` selects the six conversation kinds           |
| `--exclude <KINDS>`            | Kinds to remove from the selection                                                                            |

A window is the part of a session that `show` prints. Its anchor is the entry that you give with `--around` or in an `--at` pair. Ids must not be blank. `show` takes a top-level or a nested session id. The two counts accept zero.

The window follows the links from each entry to its parent. It skips metadata entries and the entries that have no block of a selected kind, except the marks that are described below, and it does not count them in `--before` and `--after`. So `--kinds user,assistant --before 10` prints the ten nearest turns of the conversation, whatever tool output comes between them. The anchor entry is always printed. If it is not a mark and none of its blocks has a selected kind, it prints `[No conversation text.]`. When the selection is not every kind, a second line names it, such as `Kinds: user, assistant.` `show` prints the full text of every kind, without truncation. By default it also prints the `error` of a failed request that stopped the agent, so the failed reply appears in the window even when it has no other text. With `--kinds all`, or with a list that leaves out `error`, it does not. A `>` marks the anchor entry. It does not print stored extension state, system text, summaries, images or encrypted thinking.

A compaction or a branch summary replaces part of the session with a summary in the model's context. The window marks each one that it passes, with one line in place of text. The mark does not count in `--before` and `--after`, and `--kinds` does not hide it:

```text
  2026-01-01T09:00:11.000Z  entry a11
    [Compaction: from here the model sees a summary in place of the entries before entry a1.]
```

The entry that a compaction mark names is the first entry that the model still saw in full. A compaction that kept no entry says `in place of all earlier entries`. A branch summary says `[Branch summary: from here the model sees a summary of another branch.]` The mark does not show the text of the summary. To read the summary, find the marked entry in the session file. In a pi file, the line of the entry holds the summary in `summary`. In a Claude Code file, the user line after the marked line holds the summary in `message.content`.

A fork is an entry that has more than one child entry. At a fork, `show` stops. It does not choose a branch, but prints the continuations:

```text
Stopped at fork <ENTRY_ID>. Continuations: <ID>, <ID>.
```

To follow one branch, run `show` again with `--around` set to a continuation id.

If the session id names files in more than one folder, for example because the history of a project was copied to another project, `show` stops and lists the files. To read one of them, give its folder with `--session-dir`.

### Batch windows

A batch reads one harness and one session store. The same `--before`, `--after`, `--kinds`, and `--exclude` apply to every window. In a batch, each count accepts 0 to 20 and defaults to 5. To print only the named entries, use `--before 0 --after 0`. These limits do not change the single-window form.

The report keeps the order of the pairs, including repeats. Overlapping windows stay separate, and rutter does not set a byte limit. Text output gives each window its usual labels, with a blank line between windows. JSON and TOON put the windows in one list, `windows`. If a session or entry is missing, a session is ambiguous, or a session file cannot be read, `show` reports one error and prints no windows. If several pairs fail, the error may be for a later pair.

## sessions

```text
rutter sessions [--limit <N>] [SCOPE OPTIONS]
```

| Option        | Effect                                |
| ------------- | ------------------------------------- |
| `--limit <N>` | The most sessions to list. Default 20 |

`sessions` also takes the [scope options](#scope-options). It lists the sessions that have an entry in scope, newest first:

```text
1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15
    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 5  assistant 3
    Amber garden plans grow.

1 session with entries.
Scope: 1 session; harness pi; project /Users/me/proj-a.
```

| Line   | Content                                                                               |
| ------ | ------------------------------------------------------------------------------------- |
| First  | The time of the last activity, the session id, and the id of the last entry           |
| Second | The start time, the working directory, and the numbers of user and assistant messages |
| Last   | The start of the first user message, or `[No user message.]`                          |

A session with a name has a `name:` line before the last line. To open the end of the session, give the session id and the last entry id to `show`.

With `--since` or `--until`, the last activity, the last entry, the counts and the first user message describe only the entries in that time. So `--until` shows where a session stood at that time.

## tools

```text
rutter tools [--inner] [--errors] [--tool <PATTERN>] [--call <REGEX>] [--result <REGEX>] [--full] [--limit <N>] [SCOPE OPTIONS]
```

| Option             | Effect                                                                                 |
| ------------------ | -------------------------------------------------------------------------------------- |
| `--inner`          | List only the calls that ran inside tool scripts                                       |
| `--errors`         | Only the calls that failed                                                             |
| `--tool <PATTERN>` | Only the tools whose name matches the pattern. `*` matches any text, `?` one character |
| `--call <REGEX>`   | Only the calls whose call text matches the regular expression                          |
| `--result <REGEX>` | Only the calls whose result has a text block that matches the regular expression       |
| `--full`           | Print the complete arguments and result in place of snippets                           |
| `--limit <N>`      | The most calls to print. Default 20                                                    |

`tools` also takes the [scope options](#scope-options). `--tool` ignores case, so `--tool bash` matches both `bash` and `Bash`.

`--call` and `--result` follow the regex rules of [`search`](#matching-and-ranking). For rules specific to `--inner`, see [Inner calls](#inner-calls). The call text is the tool name, a space and the arguments as JSON, as `search --kinds tool_call` shows it. A call without a result never matches `--result`. With both options, a call must match both. So `--tool bash --call '\bjj\b' --result 'working copy is stale'` lists the jj commands that stopped with that error, whatever their outcome.

Each call has one of three outcomes:

| Outcome | Meaning                                                                                         |
| ------- | ----------------------------------------------------------------------------------------------- |
| `error` | The harness marked a result of the call as failed                                               |
| `ok`    | The call has a result, and the harness did not mark it as failed                                |
| `none`  | The call has no result with text, for example because the run stopped or the result is an image |

rutter takes the outcome from the harness and does not read it from the text. The `bash` tool of pi marks every command that exits with a status other than zero, so a `grep` that finds nothing is a failure.

Some tools run other tools from inside one call: pi's `codemode` and Codex's `exec`, which run a script. The harness records a failure of a call inside the script, and rutter marks the result of the script as failed when one of them failed. The failure text of each failed inner call follows the output of the script as one more block of the result, so `--full` shows it and a `tool_result` search finds it. Without `--inner`, the script is one row. [Codex sessions](harnesses.md#tool-calls-in-code-mode) describes the Codex rules.

The calls come newest first. A call is in the time range by its own time. Its result belongs to it even when the result comes after `--until`.

```text
$ rutter --root fixtures/tools/pi tools
1. 2026-01-03T09:00:06.000Z  read  none  session aaaaaaaa-0000-4000-8000-000000000093  entry p06  call toolu_pi_pending
    {"path":"tide-table.txt"}
    no result

2. 2026-01-03T09:00:02.000Z  bash  error  session aaaaaaaa-0000-4000-8000-000000000093  entry p02  call toolu_pi_bash
    {"command":"grep -f bearings.txt chart.txt"}
    result p04: Chart check began at the east light. The route crossed the harbor, turned past t… chart. Inspect the next tide table before departure. Command exited with code 2

3. 2026-01-03T09:00:02.000Z  read  ok  session aaaaaaaa-0000-4000-8000-000000000093  entry p02  call toolu_pi_read
    {"path":"harbor.txt"}
    result p03: Harbor log: the east light is green.

3 calls.
By tool: read 2, bash 1.
Scope: 1 session; harness pi.
```

The first line of a call gives its rank, timestamp, tool, outcome, session id, entry id and call id. The call id is the id that the harness gave the call. Parallel calls share one entry but have different call ids, and a Claude Code copy of a pi session has the same call ids as the pi session. The second line starts the arguments of the call. The third line gives the entry of the result and the start and end of its text: the first and last 80 characters when the text is longer than 160. The text of a result is all of its blocks, joined, so for a script call the end shows the failure text of a failed inner call. When `--call` or `--result` matches, its snippet shows the first match, and the result snippet comes from the first block that matches. A call without a result shows `no result`.

With `--full`, the second line and the lines after it hold the complete arguments, and a `result <ENTRY>:` line comes before the complete text of the result. A result with more than one text block has a blank line between the blocks. Each line has an indent of four spaces. A result can be very long: write `--full` output to a file, or keep `--limit` small.

After the calls come the count, the number of calls for each tool, and the [Scope line](#the-scope-line). Under `--errors`, the count names `failed calls`.

### Inner calls

`tools --inner` lists individual calls inside pi's `codemode` and Codex's `exec`. It does not list the outer scripts. `--nested` still selects sub-agent session files. It does not select calls inside scripts.

`--call` matches the tool name followed by a space and the recorded arguments. If the arguments are unavailable, it matches only the name. `--result` matches the recorded output or failure text separately. `--errors` selects `error`, not `unfinished` or `unknown`. An `unfinished` call did not end before pi recorded it. `unknown` means that Codex did not record an outcome.

The time of an inner call is the time of its record, not its start time. `record_id` names the record. To open a conversation around the script with `show`, use the row's `session_id` and `parent.entry_id`, not `record_id`. Pi records the parent on the result. Codex does not record the parent ID, so rutter labels a link from start time as `inferred`. If there is no link, `parent` is `null`.

Pi records arguments, outcomes, and failure text, but not inner output. It can omit large arguments and record only their byte count. In a document, `result` and `failure` are separate. A missing value is `null`. Empty recorded output is `""`. Codex's [code-mode records](harnesses.md#tool-calls-in-code-mode) describe what it keeps. Claude Code does not give inner rows.

## skill

```text
rutter skill [--reference [<NAME>]]
rutter skill install [--global] [--agent <AGENT>]... [--dir <DIR>] [--force]
```

The build puts the agent skill into the binary: `skills/rutter/SKILL.md` and each file in `skills/rutter/references/`. So `skill` always shows the skill that matches the binary.

| Option               | Effect                                                                     |
| -------------------- | -------------------------------------------------------------------------- |
| `--reference`        | List the names of the references, one name on each line                    |
| `--reference <NAME>` | Print the reference with this name, such as `pi`, `claude-code` or `codex` |

Without an option, `skill` prints `SKILL.md`. A name that is not a reference is a usage error. The message lists the valid names. The global options do not change the output of `skill`.

### skill install

`skill install` copies the skill into a folder where agents read skills. It writes a folder with the name `rutter`, which holds `SKILL.md`, the `references/` folder and a manifest, `.rutter-skill.json`. The manifest names the version of rutter and lists each file that rutter wrote with a 64-bit FNV-1a hash of its bytes, so that a later install can tell whether anyone changed the folder.

| Option            | Effect                                                                               |
| ----------------- | ------------------------------------------------------------------------------------ |
| `--global`, `-g`  | Install into the home directory, not into the project                                |
| `--agent <AGENT>` | The layout to install: `agents` or `claude-code`. You can give it more than one time |
| `--dir <DIR>`     | Write `<DIR>/rutter`. This option replaces the scope and the layout                  |
| `--force`, `-f`   | Replace a `rutter` folder that holds other files                                     |

The scope is the folder that holds the layout. By default, the scope is the project: the nearest folder that contains `.git` or `.jj`, starting at the current directory and going up. Outside a repository, the scope is the current directory. With `--global`, the scope is the home directory, from `HOME`.

The layout is the path of the skill in the scope:

| Layout        | Folder                   | Readers                                                                                                    |
| ------------- | ------------------------ | ---------------------------------------------------------------------------------------------------------- |
| `agents`      | `.agents/skills/rutter/` | The shared folder of the Agent Skills convention. pi, Sandpiper, Codex, Cursor, Copilot and others read it |
| `claude-code` | `.claude/skills/rutter/` | Claude Code, which reads only its own folder                                                               |

Without `--agent`, the harness that runs rutter selects the layout. If `AI_AGENT` names Claude Code, the layout is `claude-code`. In all other cases, it is `agents`. `--harness` does not change the layout. If two options give the same folder, rutter writes the folder one time.

The command copies the files. It does not make symbolic links, because the source of the files is the binary. For each folder, rutter does one of these:

- If the folder does not exist, rutter writes it.
- If the folder holds the same files and the same manifest, rutter changes nothing.
- If the folder holds a copy that nobody changed, rutter deletes the folder and writes it again. A copy that nobody changed has a manifest, and its other files are exactly the files that the manifest lists, with the same hashes. This is how an earlier version's copy gets updated. A folder with exactly the binary's files and no manifest, such as a copy from rutter 0.10 or earlier when the skill has not changed since, is updated in the same way.
- If the folder holds other files, rutter stops with an error that names the folder. It then writes none of the folders. A changed file, a missing file and an extra file are all other files, and so is any file in a folder without a valid manifest.
- If the folder holds other files and you give `--force`, rutter deletes the whole folder and writes it again. So no file of an older skill stays behind.

A file in the place of the folder counts as other files. If a symbolic link is in the place of the folder, rutter compares the files in the folder that the link points to. `--force` then deletes the link, not that folder. rutter does not change the files and folders next to the `rutter` folder.

rutter prints one line for each folder: the path of the folder and the result.

```text
$ rutter skill install --agent agents --agent claude-code
/Users/me/proj/.agents/skills/rutter: installed
/Users/me/proj/.claude/skills/rutter: unchanged
```

| Result      | Meaning                                                               |
| ----------- | --------------------------------------------------------------------- |
| `installed` | The folder did not exist, and rutter wrote it                         |
| `replaced`  | The folder held other files, and `--force` replaced it                |
| `unchanged` | The folder held the same files already                                |
| `updated`   | The folder held a copy that nobody changed, and rutter wrote it again |

With `--format json` or `--format toon`, the outcomes come as one document. [Output formats](#output-formats) lists its keys.

## Scope options

`search`, `sessions` and `tools` take these options:

| Option                     | Effect                                                                                                                                                                     |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--project <PATH>`         | Only the sessions that started in exactly this directory, not in its subdirectories. A value with `*` or `?` is a pattern. You cannot use it with `--session`              |
| `--exclude-project <PATH>` | Leave out the sessions that started in this directory, or in a directory that matches this pattern. You can give it more than one time. You cannot use it with `--session` |
| `--session <ID>`           | Only the session with this complete id                                                                                                                                     |
| `--since <TIME>`           | Only entries at or after this time                                                                                                                                         |
| `--until <TIME>`           | Only entries before this time                                                                                                                                              |
| `--include-active`         | Also read the active session, the session that rutter runs in. By default, rutter leaves it out                                                                            |
| `--nested`                 | Also read the nested sessions of each selected session, such as sub-agent transcripts                                                                                      |

`--project` and `--exclude-project` build the folder name from the path as the harness does. For Codex, they compare the path with the working directory in the first line of each file. They expand `~` alone or a leading `~/` to the home directory. They do not resolve symbolic links, and they do not make sure that the path exists on the disk.

In a pattern, `*` matches any text and `?` matches one character. rutter builds a folder-name pattern with the rule of the harness and keeps the wildcards. So `--project '~/git/app*'` selects the folders of `~/git/app`, `~/git/app-review` and `~/git/app/docs`. The rule of the harness changes `/` and some other characters to `-`, so `*` also matches across `/`, and a pattern can also match a path that is different only in those characters. For Codex, a pattern matches the working directory itself, so `*` also matches `/`. A session that matches `--exclude-project` is left out, also when `--project` selects it. Its nested sessions are left out with it.

To leave out test runs in temporary directories, which macOS keeps under `/private`, use `--exclude-project '/private/*'`. [Session stores](harnesses.md) describes the active session and nested sessions.

`<TIME>` is a day, `YYYY-MM-DD`, or an RFC 3339 timestamp with `Z` or an offset, such as `2026-11-10T14:00:00-06:00`. A day is a day in the machine's time zone. `--since` starts at the start of the day, and `--until` stops at its end. So the same day in the two options selects exactly that day. Output times are UTC.

## The Scope line

`search`, `sessions` and `tools` end with a `Scope` line. Its clauses are in this order. If a clause does not apply, rutter does not print it:

```text
Scope: 1 session; harness pi; project /Users/me/proj-b; since 2026-01-02T06:00:00.000Z; active session excluded.
Scope: 12 sessions; harness pi; excluding /private/*, /Users/me/tmp/*.
```

| Clause                     | Meaning                                                             |
| -------------------------- | ------------------------------------------------------------------- |
| `<N> sessions`             | The number of session files that rutter read, nested files included |
| `harness <HARNESS>`        | The harness that rutter read                                        |
| `project <PATH>`           | The `--project` path or pattern                                     |
| `excluding <PATH>, <PATH>` | The `--exclude-project` values                                      |
| `session <ID>`             | The `--session` id                                                  |
| `since <TIME>`             | The lower time bound, in UTC                                        |
| `until <TIME>`             | The upper time bound, in UTC                                        |
| `nested sessions included` | You gave `--nested`                                                 |
| `active session excluded`  | The active session was one of the files, and rutter left it out     |

## Output formats

`--format json` and `--format toon` print the result of a command as one document instead of text. TOON is a compact form of JSON for language models. Errors stay plain text on standard error.

A document holds the same facts as the text. Each document contains all the keys, and a missing value is `null`. Each document starts with `schema_version`. The ordinary `tools` report uses version `2`. The inner report and the other commands use version `1`. The number changes if a release renames or removes a key of that report, or changes the meaning of a value. A new key does not change the number.

| Command         | Keys                                                                                                                                                                                                                                                  |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `search`        | `schema_version`, `hits` (`session_id`, `entry_id`, `timestamp`, `kind`, `score`, `snippet`), `total`, `searched`, `not_searched` (`kind`, `count`), `scope`                                                                                          |
| `sessions`      | `schema_version`, `sessions` (`session_id`, `last_activity`, `last_entry_id`, `started`, `cwd`, `name`, `user_messages`, `assistant_messages`, `first_user_snippet`), `total`, `scope`                                                                |
| `show`          | `schema_version`, `session_id`, `anchor_id`, `kinds`, `entries` (`id`, `timestamp`, `boundary`, `blocks` of `kind` and `text`), `fork` (`entry_id`, `children`, or `null`)                                                                            |
| `show --at`     | `schema_version`, `windows` (a list of single-window reports without their own `schema_version`)                                                                                                                                                      |
| `tools`         | `schema_version`, `calls` (`session_id`, `entry_id`, `call_id`, `timestamp`, `tool`, `outcome`, `result_entry_id`, `arguments`, `result`), `total`, `by_tool` (`tool`, `count`), `scope`                                                              |
| `tools --inner` | `schema_version`, `calls` (`session_id`, `record_id`, `call_id`, `timestamp`, `tool`, `outcome`, `parent` (`call_id`, `entry_id`, `attribution`), `arguments`, `arguments_bytes`, `result`, `failure`), `total`, `by_tool` (`tool`, `count`), `scope` |
| `skill install` | `schema_version`, `installations` (`destination`, `outcome`)                                                                                                                                                                                          |

`total` counts the hits, sessions or calls before `--limit`. For semantic search, `total` counts all selected blocks that rutter scored, and `not_searched` is an empty list. `by_tool` counts the calls for each tool before `--limit`, most first. For a call with the outcome `none`, `result_entry_id` and `result` are `null`. With `--full`, `arguments` and `result` hold the complete text, not snippets. The `scope` object holds the facts of the `Scope` line: `sessions`, `harness`, `project`, `exclude_projects`, `session`, `since`, `until`, `nested` and `active_excluded`. `exclude_projects` is a list, empty when you give no `--exclude-project`. A `kind` in a hit or a block can also be `error`, and a `show` document lists it in `kinds` by default. A `show` entry's `boundary` is `null`, or for a mark an object with `kind`, `compaction` or `branch_summary`, and `entry_id`, the entry that a compaction mark names. `entry_id` is `null` for a branch summary and for a compaction that kept no entry.

```text
$ rutter --harness pi --root fixtures/sessions --format toon search --keyword harbor --limit 2
schema_version: 1
hits[2]{session_id,entry_id,timestamp,kind,score,snippet}:
  aaaaaaaa-0000-4000-8000-000000000001,a13,"2026-01-02T09:00:03.000Z",user,2.08,Twin harbor signal.
  bbbbbbbb-0000-4000-8000-000000000002,b3,"2026-01-02T09:00:03.000Z",user,2.08,Twin harbor signal.
total: 3
searched[2]: user,assistant
not_searched[4]{kind,count}:
  thinking,1
  tool_call,1
  tool_result,1
  custom_message,1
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

For `search` and `sessions`, TOON is a quarter to a third smaller than pretty-printed JSON, and somewhat smaller than the text. A `show` window is mostly long text, and plain text is its smallest form.

## Exit status

| Status | Meaning                                                                             |
| ------ | ----------------------------------------------------------------------------------- |
| 0      | Success, also when nothing matched                                                  |
| 1      | rutter did not complete the command, for example because it did not find a session  |
| 2      | The command line is not valid, for example because it has two options that conflict |

## Limits

- Times must be absolute. There is no relative form such as `7d`.
- One command reads one harness.
- If someone changed the parent links in a session file by hand, rutter does not repair them.
