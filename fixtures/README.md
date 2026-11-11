# Session fixtures

These files contain invented text. `sessions/` is a session root with two working-directory folders. Each folder has one top-level session file.

## Searchable blocks

| Session | Entry | Timestamp | Content | Text |
|---|---|---|---|---|
| `aaaaaaaa-0000-4000-8000-000000000001` | `a1` | `2026-01-01T09:00:01.000Z` | User list, first block | Amber garden plans grow. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a1` | `2026-01-01T09:00:01.000Z` | User list, second block | Shared lantern river. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a2` | `2026-01-01T09:00:02.000Z` | User string | Shared garden bridge. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a3` | `2026-01-01T09:00:03.000Z` | Assistant, one block | Bright garden lantern. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a4` | `2026-01-01T09:00:04.000Z` | Assistant, first block | Silver river stones. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a4` | `2026-01-01T09:00:04.000Z` | Assistant, second block | Golden garden leaves. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a5` | `2026-01-01T09:00:05.000Z` | Assistant text beside thinking and tool call | Shared orchard ＦＵＬＬＷＩＤＴＨ. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a13` | `2026-01-02T09:00:03.000Z` | User list | Twin harbor signal. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a14` | `2026-01-02T09:01:04.000Z` | User list | Echo valley signal. |
| `aaaaaaaa-0000-4000-8000-000000000001` | `a15` | `2026-01-02T09:01:05.000Z` | User list | Echo valley signal. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b1` | `2026-01-02T09:00:01.000Z` | User string | Shared ORCHARD meadow. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b2` | `2026-01-02T09:00:02.000Z` | Assistant, one block | Quiet meadow river. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b3` | `2026-01-02T09:00:03.000Z` | User list | Twin harbor signal. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b5` | `2026-01-02T09:00:05.000Z` | Assistant, long block | A quiet path follows the coast above the water. Every morning the keeper walks past the wooden gate and checks the weather. Seabirds circle the rocks while the tide covers the sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward through the old stone tower. From the top, the keeper can see green fields beyond the cliffs and distant sails on the horizon. By evening the lamps in the village reflect on the calm water, and the path is empty again. |
| `bbbbbbbb-0000-4000-8000-000000000002` | `b6` | `2026-01-02T09:00:06.000Z` | User list | Visit the ÉCOLE today. |

Entry `b4`, at `2026-01-02T09:00:04.000Z`, has an empty assistant text block beside a tool call. It produces no searchable block.

The first session ends with an incomplete JSON line. Its other entries cover tool result, system, bash execution, custom message, custom entry, compaction, and branch summary shapes. Each excluded text has its own marker word.

The first folder also has a transcript under `<session-file-stem>/subagents/worker-1a2b3c4d5e6f.jsonl`. The second has a transcript under `subagents/<name>/`. Both are deeper than the top-level session files and must not be searched.
