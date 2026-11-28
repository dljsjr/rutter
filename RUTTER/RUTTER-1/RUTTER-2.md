---
title: "Write session corpus census and classifier sample script"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-09T17:48:40.651Z
updated_at: 2026-11-28T20:40:55.821Z
---

# Write session corpus census and classifier sample script

Write a rerunnable script that inventories the session corpus and draws the curated raw sample for the first classification run.

## Census requirements

- Read-only over `~/.sandpiper/agent/sessions` (root overridable).
- Stream file by file; do not load the corpus into memory at once.
- Pin a snapshot: every file with the line and byte counts the census actually read. Session files are append-only, so path plus line count identifies an exact prefix for the sampler.
- Emit a per-entry index (file, line, bytes, timestamp, shape) with no content, so the sampler can draw entries without re-parsing the corpus.
- Shape key: entry `type`, message `role`, `customType`, tool name on tool results, and a content signature (the sorted set of content-block types, or `string`).
- Per shape: entry count, file count, total bytes, first and last seen timestamps, and the set of field paths present.
- Record each file's scope: `session`, `temp` (cwd dir starts with `--private-var-folders-` or `--private-tmp-`), or `subagent` (any `subagents/` path segment), plus the parent session of a sub-agent transcript when the path identifies it. Record; do not exclude.
- Machine-readable output.

## Curated sample requirements

Agreed 2026-11-09. Per RUTTER-1, classifiers judge raw data and nothing is pre-filtered by value. Sub-agent transcripts are the one exclusion.

- Seeded and reproducible; every classifier reads the identical sample.
- Exclude files with scope `subagent`. Include everything else, temp-dir test sessions too.
- Session windows: contiguous runs of raw entries, so entries are judged in conversational context. Each window starts at an entry drawn uniformly from all sampled-scope entries, so a session's chance grows with its length. One window per session.
- Per-shape entries: up to a fixed number of random raw entries for every census shape, all of them for rare shapes, so nothing structural goes unseen. An entry already in a window is not drawn again.
- **Raw lines, byte for byte. No truncation and no modification of any kind.**
- Size everything in measured tokens, not bytes: o200k_base counts from `tokens.tsv` (see Sizing and Token measurements).
- A whole-session window never straddles batches.
- An entry larger than the batch budget is not dropped or cut. It gets a batch to itself, and the classifier reads as much as its own tools allow.

## Sizing (2026-11-09)

- Hard ceiling: Pi compacts a session when context exceeds the window less 16,384 reserve tokens. For GPT-6 Luna that is 255,616 tokens. A classifier that crosses it is summarizing, not reading raw data.
- The Claude ceiling is 983,616 Claude tokens (about 611k o200k at the worst measured ratio) and does not bind, provided the session really has the 1,000,000 window. A session whose provider's startup model probe fails silently gets 200,000 instead; that happened once, in the RUTTER-4 pilot. Check every run's window before trusting it; see RUTTER-4.
- Batch budget (agreed 2026-11-10): 128,000 o200k tokens of raw content. The limit is what GPT-6 Luna can work with, not its window: it classified 70 entries at 139,539 tokens and failed twice at 106 entries and 182,828 tokens (RUTTER-4).
- Superseded: a 64,000-token reserve under the Luna ceiling, which gave a 191,616 budget. The figures in the next four bullets were computed for that budget.
- No separate entry cap. Output grows with the number of entries, not their tokens, so a batch of several hundred small entries could outgrow the reserve. If runs show that, charge each entry a fixed output allowance against the same budget instead of adding a second limit.
- Oversized entry: any entry over the batch budget (60 entries). Alone in its batch.
- Session window: one batch. Consecutive entries from a random start, stopping before the entry that would exceed the budget. Simulated with sessions chosen uniformly among those of 20 or more entries: median 39 entries, 10th percentile 6, 90th 200, 99th 443. The sampler instead draws the start entry uniformly, which favours long sessions. User messages are 4% of entries.
- Per-shape draw: 5 entries per shape (all of them for the 11 shapes with 5 or fewer) is 389 entries. Shuffled and packed, that is 5 batches at the median over 200 seeds (6 at the 90th percentile), about 1 of them a single oversized entry. A packed batch holds a median of 87 entries (90th percentile 161, largest seen 251).
- `read` results carrying images are 339 entries with a median of 63k tokens. Five of them are about two thirds of the expected tokens in the per-shape draw and the reason its total swings between 0.5M and 3.6M tokens across seeds.
- Not measured: thinking and output tokens at Luna high. The measured base context is about 8,100 tokens before the classifier prompt. Check every classifier session for a `compaction` entry; a run that compacted did not read raw data and must be rerun with a smaller batch.

## Curated sample (redrawn 2026-11-10 at budget 128,000)

- `scripts/sample.py --seed 20261109 --budget 128000`, 5 per shape, 6 windows, into `.sandpiper/census/2026-11-09/sample-curated/` (ignored).
- 13 batches, 1,082 entries, 1,611,513 o200k tokens.
- Batches 1 to 6 are windows of 261, 5, 178, 49, 139 and 61 entries.
- Batches 7 to 13 are the per-shape draw: 79, 1, 1, 135, 11, 122 and 40 entries. Batches 8 and 9 are single `read` results carrying images, 191,655 and 243,849 tokens.

## First curated sample (2026-11-09, budget 191,616, superseded)

- Now at `.sandpiper/census/2026-11-09/sample-pilot-191616/`. The two pilots in RUTTER-4 used its batch 6.
- 11 batches, 1,427 entries, 1,871,642 o200k tokens.
- Batches 1 to 6 are windows of 414, 5, 243, 81, 189 and 106 entries (912,749 tokens). Batch 2 is short because the next entry would not fit.
- Batches 7 to 11 are the per-shape draw: 389 entries, 958,893 tokens. Batches 7 and 9 are single `read` results carrying images, 191,655 and 243,849 tokens.
- All 84 shapes are present. No sub-agent rows and no duplicates. An independent check of all 1,427 rows found every batch line equal to its source line and every recounted token total equal to the manifest.
- Watch batch 1: 414 judgments may outgrow the 64,000-token reserve. Watch batch 9: 243,849 tokens cannot fit GPT-6 Luna's context alongside any prompt.

## Token measurements (2026-11-09)

- `scripts/count_o200k_tokens.py CENSUS_DIR` writes `tokens.tsv`: o200k_base tokens for every indexed line (tiktoken, 28 seconds). `scripts/count_claude_tokens.py -m MODEL FILE...` counts whole files with Anthropic's token counting API, using the Claude Code OAuth token from the macOS keychain.
- Outside sub-agent transcripts: 146,813 entries, 252.2M o200k tokens, 2.35 bytes per token. Per entry: median 436 tokens, 90th percentile 2,840, 99th 16,776, 99.9th 87,596, largest 2.87M.
- 37 entries exceed 272k o200k tokens on their own. All are `read` tool results carrying images.
- Claude Haiku 5.5 and Sonnet 5.5 return identical counts. On 12 random whole sessions (562k o200k tokens) Claude counted 1.53 times the o200k tokens (range 1.47 to 1.61); on 3 image-bearing entries, 1.42 times.
- GPT-6 Luna (272k window) stays the binding limit: a batch that fills it is about 440k Claude tokens, inside the 1M Claude window.
- o200k_base matches GPT-6 Luna, verified 2026-11-09. A Luna sub-agent (thinking off) read three files one per request; the growth in its recorded prompt tokens (`input` plus `cacheRead`), less the 63-token cost of a control read, was 1 token above the tiktoken count each time: prose 9,420 against 9,419, raw transcript lines 16,015 against 16,014, base64 image data 25,255 against 25,254. tiktoken 0.14.0 itself has no `gpt-6` mapping.
- From the same probe: a fling sub-agent on Luna starts at about 8,100 prompt tokens before any batch content, and each `read` call costs about 63 tokens beyond the text it returns. Probe files: `.sandpiper/census/2026-11-09/luna-baseline/`.

## Progress

- Census: done 2026-11-09. `scripts/census.sh [-r ROOT] OUT_DIR` writes `files.tsv` (snapshot), `entries.tsv` (per-entry index), `shapes.tsv`, and `paths.tsv`. Tests: `sh tests/census_test.sh`. First run: `.sandpiper/census/2026-11-09/` (ignored), 62 seconds, 620 files, 158,036 entries.
- Token counts: done 2026-11-09 (see Token measurements). Tests: `sh tests/count_o200k_tokens_test.sh`. The Claude counter has no automated test; it was checked against the live API.
- Sampler: done 2026-11-09. `scripts/sample.py --seed N [--budget N] [--per-shape N] [--windows N] CENSUS_DIR OUT_DIR` (PEP 723, standard library only). It refuses to run if a sampled source line changed size since the census. Tests: `sh tests/sample_test.sh`.

---

# Activity Log

## 2026-11-09T18:08:12.341Z

- **title**: Write session corpus census script → Write session corpus census and classifier sample script
- **description**: 18 lines → updated (26 lines)

## 2026-11-09T18:18:02.226Z

- **description**: 26 lines → updated (29 lines)

## 2026-11-09T20:59:34.553Z

- **description**: 29 lines → updated (28 lines)

## 2026-11-09T20:59:34.647Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-09T21:05:32.825Z

- **description**: 28 lines → updated (29 lines)

## 2026-11-09T22:49:25.251Z

- **description**: 29 lines → updated (40 lines)

## 2026-11-09T22:56:37.063Z

- **description**: 40 lines → updated (41 lines)

## 2026-11-09T23:08:52.270Z

- **description**: 41 lines → updated (52 lines)

## 2026-11-09T23:30:41.023Z

- **description**: 52 lines → updated (53 lines)

## 2026-11-09T23:37:31.540Z

- **description**: 53 lines → updated (62 lines)

## 2026-11-09T23:37:31.585Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-10T01:58:11.139Z

- **description**: 62 lines → updated (63 lines)

## 2026-11-10T02:09:02.820Z

- **description**: updated

## 2026-11-10T02:32:23.649Z

- **description**: 63 lines → updated (70 lines)

## 2026-11-28T20:40:55.821Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
