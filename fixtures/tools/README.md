# Tool fixtures

`pi/` and `claude-code/` are session roots. Each has one top-level session and one nested session. `pi-nested/` is a pi session root with one session of `codemode` calls. All text is invented.

The table lists calls and results in reader order within each session. Root is the session root that holds the session. Block is the position of the block in its entry, starting at 1. A result with two text blocks has two rows. An image-only result has `-` in Block because it gives no block.

A result uses the tool name of its call. If the call is missing from the file, Tool is `-`. Error is `-` for calls and `true` or `false` for results.

In Claude Code, lines `c03` and `c04` join into entry `c03`. Its blocks use the first line's timestamp. Calls in `p06` and `c10` have no result.

The sessions also hold failed replies, which give no tool blocks. `p06` is an aborted reply and gives no `error` block. `p08` failed with `markerretried`, and pi retried it in `p09`, so it gives only its thinking. `p09` failed with `markerratelimit` before the user message `p10`, so it gives one `error` block. `c11` is a Claude Code `isApiErrorMessage` reply, and its text `markerapierror` is one `error` block.

In `pi-nested/`, each `codemode` result holds `nestedCalls`, the record that pi keeps of the calls that a tool makes to other tools. A result is an error when pi marked it with `isError`, or when a call in `nestedCalls` has the status `error`. The `error` text of each failed call is one more block after the text of the result. Each result has a header block and an output block, except `s09`, which has only its header.

- `s03`: every call succeeded.
- `s05`: a `bash` call failed. Its failure text is block 3.
- `s07`: an `edit` call and a `bash` call failed. Their failure texts are blocks 3 and 4, in the order of the calls.
- `s09`: pi marked the result with `isError`, and no call failed. It gets no extra block.
- `s11`: a call has the status `unfinished`, and `complete` is false. An unfinished call is not a failure.
- `s13`: the failed `write` call has `argumentsBytes` in place of `arguments`. Its failure text is block 3.
- `s15`: an older result that has only `details.calls`. rutter does not read `details`, so its failed call gives no mark.

| Root          | Session                                                              | Entry  | Timestamp                  | Block | Call ID                  | Tool       | Error |
| ------------- | -------------------------------------------------------------------- | ------ | -------------------------- | ----: | ------------------------ | ---------- | ----- |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p02`  | `2026-01-03T09:00:02.000Z` |     2 | `toolu_pi_bash`          | `bash`     | -     |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p02`  | `2026-01-03T09:00:02.000Z` |     3 | `toolu_pi_read`          | `read`     | -     |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p03`  | `2026-01-03T09:00:03.000Z` |     1 | `toolu_pi_read`          | `read`     | false |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p04`  | `2026-01-03T09:00:04.000Z` |     1 | `toolu_pi_bash`          | `bash`     | true  |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p05`  | `2026-01-03T09:00:05.000Z` |     1 | `toolu_pi_orphan`        | -          | true  |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093`                               | `p06`  | `2026-01-03T09:00:06.000Z` |     1 | `toolu_pi_pending`       | `read`     | -     |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093/subagents/worker-93a1b2c3d4e5` | `pn02` | `2026-01-03T09:00:32.000Z` |     1 | `toolu_pi_nested`        | `bash`     | -     |
| `pi`          | `aaaaaaaa-0000-4000-8000-000000000093/subagents/worker-93a1b2c3d4e5` | `pn03` | `2026-01-03T09:00:33.000Z` |     1 | `toolu_pi_nested`        | `bash`     | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s02`  | `2026-01-02T09:00:02.000Z` |     1 | `toolu_pi_script_ok`     | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s03`  | `2026-01-02T09:00:03.000Z` |     1 | `toolu_pi_script_ok`     | `codemode` | false |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s03`  | `2026-01-02T09:00:03.000Z` |     2 | `toolu_pi_script_ok`     | `codemode` | false |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s04`  | `2026-01-02T09:00:04.000Z` |     1 | `toolu_pi_script_bash`   | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s05`  | `2026-01-02T09:00:05.000Z` |     1 | `toolu_pi_script_bash`   | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s05`  | `2026-01-02T09:00:05.000Z` |     2 | `toolu_pi_script_bash`   | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s05`  | `2026-01-02T09:00:05.000Z` |     3 | `toolu_pi_script_bash`   | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s06`  | `2026-01-02T09:00:06.000Z` |     1 | `toolu_pi_script_two`    | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s07`  | `2026-01-02T09:00:07.000Z` |     1 | `toolu_pi_script_two`    | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s07`  | `2026-01-02T09:00:07.000Z` |     2 | `toolu_pi_script_two`    | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s07`  | `2026-01-02T09:00:07.000Z` |     3 | `toolu_pi_script_two`    | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s07`  | `2026-01-02T09:00:07.000Z` |     4 | `toolu_pi_script_two`    | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s08`  | `2026-01-02T09:00:08.000Z` |     1 | `toolu_pi_script_throw`  | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s09`  | `2026-01-02T09:00:09.000Z` |     1 | `toolu_pi_script_throw`  | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s10`  | `2026-01-02T09:00:10.000Z` |     1 | `toolu_pi_script_early`  | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s11`  | `2026-01-02T09:00:11.000Z` |     1 | `toolu_pi_script_early`  | `codemode` | false |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s11`  | `2026-01-02T09:00:11.000Z` |     2 | `toolu_pi_script_early`  | `codemode` | false |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s12`  | `2026-01-02T09:00:12.000Z` |     1 | `toolu_pi_script_large`  | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s13`  | `2026-01-02T09:00:13.000Z` |     1 | `toolu_pi_script_large`  | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s13`  | `2026-01-02T09:00:13.000Z` |     2 | `toolu_pi_script_large`  | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s13`  | `2026-01-02T09:00:13.000Z` |     3 | `toolu_pi_script_large`  | `codemode` | true  |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s14`  | `2026-01-02T09:00:14.000Z` |     1 | `toolu_pi_script_legacy` | `codemode` | -     |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s15`  | `2026-01-02T09:00:15.000Z` |     1 | `toolu_pi_script_legacy` | `codemode` | false |
| `pi-nested`   | `aaaaaaaa-0000-4000-8000-000000000130`                               | `s15`  | `2026-01-02T09:00:15.000Z` |     2 | `toolu_pi_script_legacy` | `codemode` | false |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c02`  | `2026-01-04T09:00:02.000Z` |     1 | `toolu_cc_bash`          | `Bash`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c02`  | `2026-01-04T09:00:02.000Z` |     2 | `toolu_cc_read`          | `Read`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c03`  | `2026-01-04T09:00:03.000Z` |     1 | `toolu_cc_bash`          | `Bash`     | true  |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c03`  | `2026-01-04T09:00:03.000Z` |     2 | `toolu_cc_read`          | `Read`     | false |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c03`  | `2026-01-04T09:00:03.000Z` |     3 | `toolu_cc_read`          | `Read`     | false |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c05`  | `2026-01-04T09:00:05.000Z` |     1 | `toolu_cc_false`         | `Bash`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c06`  | `2026-01-04T09:00:06.000Z` |     1 | `toolu_cc_false`         | `Bash`     | false |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c07`  | `2026-01-04T09:00:07.000Z` |     1 | `toolu_cc_image`         | `Read`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c08`  | `2026-01-04T09:00:08.000Z` |     - | `toolu_cc_image`         | `Read`     | false |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c09`  | `2026-01-04T09:00:09.000Z` |     1 | `toolu_cc_orphan`        | -          | true  |
| `claude-code` | `11111111-0000-4000-8000-000000000093`                               | `c10`  | `2026-01-04T09:00:10.000Z` |     1 | `toolu_cc_pending`       | `Read`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093/subagents/agent-worker-a93b2c` | `cn02` | `2026-01-04T09:00:32.000Z` |     1 | `toolu_cc_nested`        | `Bash`     | -     |
| `claude-code` | `11111111-0000-4000-8000-000000000093/subagents/agent-worker-a93b2c` | `cn03` | `2026-01-04T09:00:33.000Z` |     1 | `toolu_cc_nested`        | `Bash`     | true  |
