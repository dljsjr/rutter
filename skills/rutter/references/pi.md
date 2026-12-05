# pi

Read this when pi runs you, or when you read pi sessions with `--harness pi`. Sandpiper is pi with its own configuration directory, so this page applies to Sandpiper too.

## The store

Without `--root` or `--session-dir`, `--harness pi` reads the first of:

1. the session directory in `PI_CODING_AGENT_SESSION_DIR`, which holds session files directly, so `--project` cannot be used with it;
2. `$PI_CODING_AGENT_DIR/sessions`;
3. `~/.sandpiper/agent/sessions`, when `AI_AGENT` is `sandpiper`;
4. `~/.pi/agent/sessions`.

The store has one folder for each working directory: the path without its leading `/`, with `/`, `\` and `:` changed to `-`, between `--` and `--`, as in `--Users-me-proj--`. A session file is named `<TIME>_<SESSION_ID>.jsonl`.

## Your own session

pi's bash tool sets `PI_SESSION_ID` and `PI_SESSION_FILE` for every command. Name your own session with `--session "$PI_SESSION_ID"`.

A sub-agent's session is nested below the session that started it, as `<SESSION>/subagents/<NAME>-<ID>.jsonl`. Its rutter id is the path of `$PI_SESSION_FILE` from the parent's id, without `.jsonl`, as in `PARENT_ID/subagents/NAME-HASH`, so `--session "$PI_SESSION_ID"` does not find it.

## What the sessions hold

- A message that an extension or the harness puts into the conversation, such as a notification, is a `custom_message`. A user turn can also carry harness notices in its text.
- The `bash` tool marks every command that exits with a status other than zero as failed, and its result ends with `Command exited with code N`.
- Tool names are lower case, such as `bash`, `read` and `edit`.
- `codemode` runs a JavaScript script that calls other tools. pi records those inner calls on the result, and rutter marks the `codemode` result as failed when one of them failed, also when the script caught the failure and its output says `Script completed`. The failure text of each failed inner call follows the output of the script, so the end of a `tools` row's snippet shows it, and `--full` prints it whole. Use `tools --inner` to find an individual call. Pi does not record inner output, even when the outer script says `(no output)`. `--result` finds recorded failure text. If pi omits large arguments, `arguments_bytes` gives their size. It can also omit whole calls. The `parent.entry_id` is the script's result entry. Include preceding entries in `show` to see the script.

## The session file

Each line is one JSON object with `type`, `id`, `parentId` and `timestamp`. An entry id from rutter is the `id` of its line, and your own file is `$PI_SESSION_FILE`. A session that is still running can end with a partial line: skip a line that does not parse.

| `type`           | Other fields                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `session`        | The first line, with the session's `cwd`                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `message`        | `message`, with `role` (`user`, `assistant`, `toolResult`) and `content`. A reply also has `stopReason`, `model`, `usage`, and `errorMessage` when it failed or was aborted. pi retries a failed reply as its child, and rutter reads `errorMessage` as `error` only when no reply follows before the next user message. A `toolResult` also has `toolCallId`, `toolName` and `isError`, and `nestedCalls` when the tool called other tools: `calls` with `name`, `arguments`, `status` and `error` |
| `custom_message` | `customType`, `content`, and sometimes `details`                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `custom`         | `customType` and `data`: state that an extension stored, which the model never saw                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `compaction`     | `summary`, and `firstKeptEntryId`, the first entry that the model still saw in full                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `branch_summary` | `summary` of the branch that the session left, and `fromId`                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `context_edit`   | `targetId` and `replacement`: from here the model sees the replacement in place of the target entry's content, or nothing of it when `replacement` is `null`. rutter does not mark it                                                                                                                                                                                                                                                                                                               |

Other types include `model_change`, `thinking_level_change` and `session_info`.
