# Claude Code

Read this when Claude Code runs you, or when you read Claude Code sessions with `--harness claude-code`.

## The store

`--harness claude-code` reads `~/.claude/projects`. Inside Claude Code, rutter reads this store by default; pass `--harness pi` to read pi sessions.

The store has one folder for each working directory: the path with every character that is not an ASCII letter or digit changed to `-`, as in `-Users-me-proj`. A session file is named `<SESSION_ID>.jsonl`.

## Your own session

Claude Code sets `CLAUDE_CODE_SESSION_ID` for the commands that it runs. Name your own session with `--session "$CLAUDE_CODE_SESSION_ID"`. A sub-agent's transcript is nested below its parent, as `<SESSION>/subagents/agent-<NAME>-<HASH>.jsonl`.

## What the sessions hold

- Tool names are capitalized, such as `Bash`, `Read` and `Edit`.
- A tool result is marked failed with `is_error`. A call that was interrupted before its result came back has a failed result that says so.
- User lines also hold slash commands and their local output, messages from teammate agents and task notifications, so `user_messages` can be far larger than what the user wrote.

## Copies of pi sessions

A pi session that runs through a Claude Code provider leaves a copy in this store. Count each such session once, from the pi store, unless the copy is the only record. A copy:

- has the same `call_id` values as its pi original, so `tools` rows can be matched exactly;
- uses pi's lower-case tool names, such as `bash`, where Claude Code's own are `Bash`;
- is often named after the pi session, as in `<HARNESS>:<PI-SESSION-ID>` or `<HARNESS> — <AGENT>`.

rutter treats copies as ordinary sessions, so it does not leave out the copy of the pi session that runs it: when you search this store from such a session, drop the hits from your own conversation.

## The session file

Each line is one JSON object with `type`, `uuid`, `parentUuid`, `timestamp`, `sessionId` and usually `cwd`. Claude Code writes one line for each part of a reply, and the lines of one reply share `message.id`. rutter joins them into one entry, whose id is the `uuid` of its first line, and joins the results of that reply's tool calls into the next entry.

- `message` holds `role` and `content`. In an assistant reply, a `tool_use` block has `id`, `name` and `input`.
- A tool result is a `tool_result` block in a user line, with `tool_use_id`, `content` (a string or a list of blocks) and `is_error`, which is `true` for a failure and absent or `false` otherwise.
- A reply with `isApiErrorMessage` `true` and `model` `<synthetic>` is Claude Code's own report of a failed request, after its retries, which are `system` lines with `subtype` `api_error`. rutter reads its text as `error`.
- A compaction is a `system` line with `subtype` `compact_boundary`, whose `compactMetadata.preservedSegment.headUuid` names the first line that the model still saw in full. The user line after it, with `isCompactSummary` `true`, holds the summary in `message.content`.
- A session that is still running can end with a partial line: skip a line that does not parse.
