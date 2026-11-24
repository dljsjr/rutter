# Claude Code session fixtures

These files contain invented text. `projects/` is a session root with two working-directory folders. Each folder has one top-level session file.

## Searchable blocks

| Session                                | Entry | Timestamp                  | Kind             | Content                                         | Text                        |
| -------------------------------------- | ----- | -------------------------- | ---------------- | ----------------------------------------------- | --------------------------- |
| `11111111-0000-4000-8000-000000000001` | `a01` | `2026-01-01T09:00:01.000Z` | `user`           | User string                                     | Plan the harbor garden.     |
| `11111111-0000-4000-8000-000000000001` | `a02` | `2026-01-01T09:00:02.000Z` | `assistant`      | Assistant text                                  | Bright garden lantern.      |
| `11111111-0000-4000-8000-000000000001` | `a03` | `2026-01-01T09:00:03.000Z` | `thinking`       | Readable thinking                               | Consider harbor routes.     |
| `11111111-0000-4000-8000-000000000001` | `a03` | `2026-01-01T09:00:03.000Z` | `tool_call`      | First parallel tool call                        | Read {"path":"harbor map"}  |
| `11111111-0000-4000-8000-000000000001` | `a03` | `2026-01-01T09:00:03.000Z` | `tool_call`      | Second parallel tool call                       | Grep {"pattern":"garden"}   |
| `11111111-0000-4000-8000-000000000001` | `a07` | `2026-01-01T09:00:07.000Z` | `tool_result`    | Tool result string                              | Harbor map result.          |
| `11111111-0000-4000-8000-000000000001` | `a07` | `2026-01-01T09:00:07.000Z` | `tool_result`    | Tool result list, first text                    | Garden grep result.         |
| `11111111-0000-4000-8000-000000000001` | `a07` | `2026-01-01T09:00:07.000Z` | `tool_result`    | Tool result list, second text                   | Second garden line.         |
| `11111111-0000-4000-8000-000000000001` | `a09` | `2026-01-01T09:00:09.000Z` | `thinking`       | Thinking, first of three blocks                 | Quiet harbor thought.       |
| `11111111-0000-4000-8000-000000000001` | `a09` | `2026-01-01T09:00:09.000Z` | `assistant`      | Assistant text, second of three blocks          | Garden answer.              |
| `11111111-0000-4000-8000-000000000001` | `a09` | `2026-01-01T09:00:09.000Z` | `tool_call`      | Tool call, third of three blocks                | Bash {"command":"ls"}       |
| `11111111-0000-4000-8000-000000000001` | `a10` | `2026-01-01T09:00:10.000Z` | `custom_message` | Meta user string                                | Harbor meta note.           |
| `11111111-0000-4000-8000-000000000001` | `a11` | `2026-01-01T09:00:11.000Z` | `user`           | User list, first text                           | Garden list first.          |
| `11111111-0000-4000-8000-000000000001` | `a11` | `2026-01-01T09:00:11.000Z` | `user`           | User list, second text                          | Garden list second.         |
| `11111111-0000-4000-8000-000000000001` | `a12` | `2026-01-01T09:00:12.000Z` | `user`           | Queued command, prompt mode                     | Queued harbor question.     |
| `11111111-0000-4000-8000-000000000001` | `a13` | `2026-01-01T09:00:13.000Z` | `custom_message` | Queued command, other mode                      | markerqueuedother           |
| `11111111-0000-4000-8000-000000000001` | `a14` | `2026-01-01T09:00:14.000Z` | `custom_message` | Queued command, prompt mode with its own isMeta | markerqueuedmeta            |
| `11111111-0000-4000-8000-000000000001` | `a19` | `2026-01-01T09:00:19.000Z` | `user`           | User string, in another working directory       | Garden after compaction.    |
| `11111111-0000-4000-8000-000000000001` | `a20` | `2026-01-01T09:00:20.000Z` | `assistant`      | Assistant text                                  | Harbor wrap-up.             |
| `22222222-0000-4000-8000-000000000002` | `b01` | `2026-01-02T09:00:01.000Z` | `user`           | User string                                     | Harbor survey begins.       |
| `22222222-0000-4000-8000-000000000002` | `b02` | `2026-01-02T09:00:02.000Z` | `assistant`      | Assistant text                                  | Garden path east.           |
| `22222222-0000-4000-8000-000000000002` | `b03` | `2026-01-02T09:00:03.000Z` | `custom_message` | Meta user list                                  | Garden meta list.           |
| `22222222-0000-4000-8000-000000000002` | `b04` | `2026-01-02T09:00:04.000Z` | `tool_call`      | Tool call                                       | Read {"path":"garden gate"} |
| `22222222-0000-4000-8000-000000000002` | `b05` | `2026-01-02T09:00:05.000Z` | `tool_result`    | Tool result string                              | Harbor gate result.         |
| `22222222-0000-4000-8000-000000000002` | `b08` | `2026-01-02T09:00:08.000Z` | `thinking`       | Readable thinking                               | Garden thoughts.            |

## Entries without blocks

- Line `a04` has empty thinking in reply entry `a03`.
- Line `a08` has an image and a `tool_reference` beside its text results in entry `a07`; `a11` and `b07` have images.
- `a15` and `b06` are attachments that are not text: a hook result, and a queued command with a list prompt. `a16` and `b09` are `system` entries.
- `a17` is a compaction boundary with a null `parentUuid` and `logicalParentUuid` `a16`. It has no `compactMetadata`, so it keeps no entry. `a18` is the compaction summary that follows it.
- Lines `a03` through `a06` share `message.id` `reply-a03`. Entry `a03` contains their thinking and two parallel tool calls. Its only child, results entry `a07`, contains lines `a07` and `a08`. Entry `a09` follows the results.
- All other assistant lines have distinct message ids.
- The working directory of the first session changes from `/Users/me/proj-a` to `/Users/me/proj-a/sub` at `a19`.

## Lines that are not entries

The first session has a `custom-title` line, an `ai-title` line, an `api-request-blob` line and a `last-prompt` line, none with a `uuid`. The second session has an `ai-title` line only. The first session ends with an incomplete JSON line.

The first folder also has a nested session under `<session-file-stem>/subagents/agent-a1b2c3.jsonl`. It is searched only with `--nested`.

Each text that must not be found without `--nested` has its own marker word: `markerqueuedlist` and `markersystemtwo` in the second session, `markersystem`, `markerattachment`, `markersummary`, `markerblob` and `markersubagent` in the first folder.

`markerqueuedother` and `markerqueuedmeta` are found: they are `custom_message` blocks.
