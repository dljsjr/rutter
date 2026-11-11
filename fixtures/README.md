# Session fixtures

These files contain invented text. `sessions/` is a session root with two working-directory folders. Each folder has one top-level session file.

## Searchable blocks

| Session | Entry | Timestamp | Kind | Content | Text |
|---|---|---|---|---|---|
| `aaaaaaaa-0000-4000-8000-000000000001` | `a1` | `2026-01-01T09:00:01.000Z` | `user` | User list, first block | Amber garden plans grow. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a1` | `2026-01-01T09:00:01.000Z` | `user` | User list, second block | Shared lantern river. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a2` | `2026-01-01T09:00:02.000Z` | `user` | User string | Shared garden bridge. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a3` | `2026-01-01T09:00:03.000Z` | `assistant` | Assistant, one block | Bright garden lantern. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a4` | `2026-01-01T09:00:04.000Z` | `assistant` | Assistant, first block | Silver river stones. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a4` | `2026-01-01T09:00:04.000Z` | `assistant` | Assistant, second block | Golden garden leaves. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a5` | `2026-01-01T09:00:05.000Z` | `assistant` | Assistant text beside thinking and tool call | Shared orchard ＦＵＬＬＷＩＤＴＨ. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a5` | `2026-01-01T09:00:05.000Z` | `thinking` | Thinking beside assistant text | markerthinking |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a5` | `2026-01-01T09:00:05.000Z` | `tool_call` | Tool call beside assistant text | read {"path":"markertoolcall"} |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a6` | `2026-01-01T09:00:06.000Z` | `tool_result` | Tool result list | markertoolresult |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a9` | `2026-01-01T09:00:09.000Z` | `custom_message` | Custom message string | markercustommessage |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a13` | `2026-01-02T09:00:03.000Z` | `user` | User list | Twin harbor signal. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a14` | `2026-01-02T09:01:04.000Z` | `user` | User list | Echo valley signal. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a15` | `2026-01-02T09:01:05.000Z` | `user` | User list | Echo valley signal. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b1` | `2026-01-02T09:00:01.000Z` | `user` | User string | Shared ORCHARD meadow. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b2` | `2026-01-02T09:00:02.000Z` | `assistant` | Assistant, one block | Quiet meadow river. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b3` | `2026-01-02T09:00:03.000Z` | `user` | User list | Twin harbor signal. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b4` | `2026-01-02T09:00:04.000Z` | `tool_call` | Tool call beside empty text | read {"path":"notes.txt"} |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b5` | `2026-01-02T09:00:05.000Z` | `assistant` | Assistant, long block | A quiet path follows the coast above the water. Every morning the keeper walks past the wooden gate and checks the weather. Seabirds circle the rocks while the tide covers the sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward through the old stone tower. From the top, the keeper can see green fields beyond the cliffs and distant sails on the horizon. By evening the lamps in the village reflect on the calm water, and the path is empty again. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b6` | `2026-01-02T09:00:06.000Z` | `user` | User list | Visit the ÉCOLE today. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b7` | `2026-01-02T09:00:07.000Z` | `tool_result` | Tool result list | harbor beacon result. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b8` | `2026-01-02T09:00:08.000Z` | `tool_result` | Tool result string | String beacon result. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b9` | `2026-01-02T09:00:09.000Z` | `tool_result` | Tool result text beside image | Image result text. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b10` | `2026-01-02T09:00:10.000Z` | `custom_message` | Custom message string | harbor custom note. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b11` | `2026-01-02T09:00:11.000Z` | `custom_message` | Custom message list | List custom note. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b12` | `2026-01-02T09:00:12.000Z` | `thinking` | Readable thinking beside encrypted thinking | Consider harbor routes. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b13` | `2026-01-02T09:00:13.000Z` | `tool_call` | Tool call with arguments | read {"path":"harbor beacon"} |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b13` | `2026-01-02T09:00:13.000Z` | `tool_call` | Tool call with empty arguments | empty {} |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b13` | `2026-01-02T09:00:13.000Z` | `tool_call` | Tool call without arguments | missing |

Entry `b4`, at `2026-01-02T09:00:04.000Z`, has an empty assistant text block beside a tool call. Its empty text produces no block.

The first session ends with an incomplete JSON line. Its other entries cover system, bash execution, custom entry, compaction, and branch summary shapes. Each excluded text has its own marker word.

The first folder also has a transcript under `<session-file-stem>/subagents/worker-1a2b3c4d5e6f.jsonl`. The second has a transcript under `subagents/<name>/`. Both are deeper than the top-level session files and must not be searched.
