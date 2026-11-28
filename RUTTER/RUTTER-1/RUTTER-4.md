---
title: "Author classifier sub-agent system prompts and briefs"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-09T17:48:40.729Z
updated_at: 2026-11-28T20:40:55.821Z
depends_on:
  - RUTTER-2
  - RUTTER-3
---

# Author classifier sub-agent system prompts and briefs

Author the system prompt and task brief for the three classifier sub-agents.

## Requirements

- Embed the JSON Schema from RUTTER-3 in the system prompt with explicit "output only JSON matching this schema" instructions.
- Use one shared prompt for all three classifiers so differences come from the model, not the instructions.
- Each batch runs on a fresh sub-agent. The brief is per batch and self-contained: sub-agents do not see the parent conversation. Include absolute paths to the batch file, the census output, and the Pi format spec.
- Explain what rutter is for (session-history recall for agents) so value judgments have a basis.
- Do not state our hypotheses about which shapes, roles, or tools are noise (RUTTER-1). The structural spec is fine; value judgments are the classifiers' job.
- Fit prompt, batch, and output within the smallest classifier context window (GPT-6 Luna, 272k).
- The exploratory run needs its own brief: same schema and stance, but the classifier chooses what to read. Write it after the curated run.

## Classifier configuration

| Model | Model id | Thinking |
|---|---|---|
| Haiku 5.5 | `claude-haiku-5-5` | medium |
| Sonnet 5.5 | `claude-sonnet-5-5` | low |
| GPT-6 Luna | `openai-codex/gpt-6-luna` | high |

## Built (2026-11-09)

- Agent definition: `.sandpiper/agents/rutter-classifier.md`. It holds the shared role text with the schema embedded, limits tools to `read`, `bash` and `write`, and loads no context files, skills or MCP. A test keeps the embedded schema equal to the schema file.
- Task brief: `scripts/classifier_brief.sh SAMPLE_DIR BATCH CLASSIFIER OUTPUT_DIR` prints the per-batch brief, so every classifier gets the same words. Classifier ids: `haiku-5.5-medium`, `sonnet-5.5-low`, `gpt-6-luna-high`.
- Run check: `scripts/run_usage.sh SESSION...` reports requests, peak prompt tokens, output and reasoning tokens, and compactions for a sub-agent session.
- The brief offers the Pi format spec as an optional reference. It does not offer the census tables: corpus frequency is not needed to judge an entry and reading it costs reserve.
- Tests: `sh tests/classifier_prompt_test.sh`, `sh tests/run_usage_test.sh`.

## Pilot on batch 6 (2026-11-09): all three runs unusable

Batch 6 is a window of 106 entries, 182,828 o200k tokens. Outputs: `.sandpiper/census/2026-11-09/classification/curated/`. Sessions: `<rutter session>/subagents/pilot-*.jsonl`.

- GPT-6 Luna at high (2m59s): read the whole batch except 56k characters of one 96k-character line. Peak prompt 184,593 tokens, 1,681 reasoning tokens, no compaction. It then wrote its judgments with a Python script that assigned a value by role: 4 distinct `why` texts across 106 judgments. Valid against the schema, but not per-entry judgment.
- Claude Haiku 5.5 at medium (2m09s): the first `read` returned 51 KB, which did not reach the model inline. Haiku then clipped every line with `cut` and judged from about a fifth of the batch. It marked 69 of 106 judgments `partial`. Its output is per-entry: 91 distinct `why` texts, about 214 bytes per judgment.
- Claude Sonnet 5.5 at low: read lines 1 to 86 in smaller chunks, then Pi compacted the session at 183,889 prompt tokens, because the session had registered a 200,000 window (see below). The compaction summary was empty of content and the sub-agent hung for 25 minutes until closed. No output.

## What the pilot showed

- The 200,000 window was a one-off, not the real limit. Both Claude pilot sessions (started 01:29:21Z) recorded `usage.contextWindow` 200000 in their fling `status.json`. Nine other fling runs of `claude-sonnet-5-5` recorded 1000000, as did three probes at 02:07Z with the same agent definition, alone and three at once. The provider gives a model a conservative 200,000 window when its startup probe (Claude Code `initialize`, or `GET /v1/models`) fails, and it does so silently. Which probe failed is unknown; the provider's log was not enabled. GPT-6 Luna stays the binding limit and the 191,616 budget stands.
- Reported to the provider's maintainer on 2026-11-10: the silent 200,000 fallback, the empty compaction summary and hang, and the tool-result limit below. The reply, from reading the provider's code, not from measurement:
  - The 200,000 fallback is deliberate, with no retry, no log line and no setting to pin the window. Checking the window after spawn is the reliable guard.
  - Threshold compaction that pi starts is a known open problem on this provider. The empty summary was not known. At the correct window the threshold would not have fired.
  - The 50,000-character limit is Claude Code's, not the provider's, and has no setting today. Reads under 45,000 characters are the right workaround.
- Through Claude Code, a tool result of 51,176 characters did not reach the model; Claude Code saved it to a file and gave the model the path. Results of 48,853 characters and smaller arrived. The limit looks like 50,000 characters, which every full 51,200-byte `read` chunk exceeds.
- A classifier that is told the batch nearly fills its context may shortcut the judging. The role text must forbid generating judgments with code.
- A schema-valid output can still be worthless. Each run needs mechanical checks beyond validity: no compaction, how much of the batch the tool results covered, and how many distinct `why` texts the judgments have.

## Changes after the first pilot (2026-11-10)

- The brief now carries a reading plan: `read` steps that each return under 45,000 bytes, and `cut -c` slices of 40,000 characters for longer lines. The classifier may stop slicing a long line once it can judge the entry, and then sets `partial`.
- The role text forbids producing the output, or any judgment, with a script, a loop or a template, and limits bash to the plan's slice steps and the check command.
- The brief gives the validator command. The classifier runs it and fixes what it prints with `edit`, which is now in the tool list.
- `run_usage.sh` also reports the characters that tool results returned, to compare with the size of the batch.
- Spawn the Claude classifiers one at a time and read `usage.contextWindow` from each run's fling `status.json` before the next: 1000000 for the Claude models, 272000 for GPT-6 Luna. Close and respawn a run that shows anything else.

## Second pilot on batch 6 (2026-11-10)

Outputs: `classification/curated/`. The first pilot's outputs moved to `classification/pilot-1/`.

- Claude Sonnet 5.5 at low (2m28s): window 1,000,000, no compaction, peak prompt 271,057 Claude tokens. Valid. 106 judgments with 82 distinct `why` texts, 1 marked `partial` (it read one of the three slices of line 62). Values: 0 for 10 entries, 1 for 65, 2 for 20, 3 for 11.
- Claude Haiku 5.5 at medium (3m12s): window 1,000,000, no compaction, peak prompt 329,226 Claude tokens. Read the whole batch. Valid. 106 judgments with 83 distinct `why` texts. Values: 0 for 45, 1 for 43, 2 for 17, 3 for 1.
- Sonnet and Haiku gave the same value to 45 of 106 entries and were within one step on 105.
- GPT-6 Luna at high (1m27s): followed every step of the plan and received the whole batch (471,607 characters, peak prompt 188,989 tokens, no compaction). It then reported that the reads were partial and wrote nothing. Failed.

## GPT-6 Luna breaks between 140k and 183k tokens

Same prompt, shorter prefixes of batch 6:

- 5 entries, 9,250 tokens (batch 2): valid, 40 seconds.
- 40 entries, 68,950 tokens: valid, 38 distinct `why` texts, 2m31s, peak prompt 81,393.
- 70 entries, 139,539 tokens: valid, 65 distinct `why` texts, two rounds of validator fixes, 3m58s, peak prompt 155,358.
- 106 entries, 182,828 tokens: failed twice, once by scripting its judgments and once by refusing.

No compaction in any of these, so the window is not the cause. The tests do not separate token count from entry count: the largest batch Luna has classified is 70 entries. Luna writes about 65 output tokens for each judgment.

## Entry index (2026-11-10)

- Budget agreed at 128,000 tokens and the sample redrawn (RUTTER-2). GPT-6 Luna then refused the 261-entry batch 1 at 114,336 tokens: it had read everything, but its reasoning stalled on reconstructing ids and line numbers, and it cited the `read` tool's report of one more line after the last.
- Fix: the brief now ends with an entry index, the line number and `id` of every entry, and the role text says to take ids from it and that the extra line does not exist. With the index Luna classified batch 1 on the first try: 261 judgments, 261 distinct `why` texts, valid without a fix round, 5m15s.
- Luna's limit was recalling ids across a long context, not token count or entry count as such. The 182,828-token failure was not retested with the index.
- The spawn prompt is now three lines that point at a brief file under `.sandpiper/census/2026-11-09/briefs/`; the classifier reads it first. `scripts/run_report.sh` prints one status row for each classifier and batch.

## Curated run (2026-11-10): complete

- 13 batches by 3 classifiers: 39 runs, all valid, no compactions, 3,246 judgments over 1,082 entries, 349 proposed rules, 177 observations. Every Claude run had the 1,000,000 window. Outputs and `run-report.tsv`: `.sandpiper/census/2026-11-09/classification/curated/` (ignored).
- Run time: Sonnet 20 seconds to 2m43s, Haiku 26 seconds to 4m20s, Luna 44 seconds to 9m31s.
- Value shares, 0 to 3: Sonnet 45%, 34%, 13%, 8%; Haiku 55%, 27%, 13%, 5%; Luna 13%, 45%, 32%, 9%. The sample takes 5 entries from every shape, so these are not shares of the corpus.
- Agreement: Sonnet and Haiku gave the same value to 69% of entries and were within one step on 99%. Sonnet and Luna: 43% and 91%. Haiku and Luna: 34% and 87%. All three identical on 27%; a spread of two or more on 15%. All three said 0 or 1 for 54% and 2 or 3 for 13%.
- Deviations: Sonnet wrote batch 12 through a Python script holding 122 hand-written judgments as literals, against the role text but not templated. Luna marked 13 entries of batch 5 `partial` although its reads covered the batch, and read 92% of batch 3 without marking any. Haiku several times first wrote the schema into the output file and then corrected it.
- On the two single-entry image batches (8 and 9) Sonnet read 12% to 14% of the line, Haiku 28% and 100%, Luna 100% of both.

## Found after the run: GPT-6 Luna's judgments drift off their lines

- In long batches Luna's text for a line describes a neighbouring entry. In batch 1, lines 208 to 219, each `what` describes the next entry (line 215 is a `write` result; Luna's text describes line 216, a commit). Lines 40 to 47 of the same batch are aligned, so the drift builds up.
- The validator cannot see this: the ids are right because they come from the entry index.
- Signs across the run: of the 40 user messages in the sample, Sonnet and Haiku each label all 40 as user messages; Luna labels 31. Luna gives the same value as Sonnet on 19% of the 261-entry batch but on 51% to 71% of the batches of unrelated entries; Haiku shows no such pattern.
- Luna's judgments are not reliable for a single entry, and its higher ratings are partly this error. Do not reconcile with them as they stand.

## Open

- Decide what to do about GPT-6 Luna: rerun it with a protocol that keeps lines aligned, or leave it out.
- Reconcile the classifiers' judgments and merge their rules (RUTTER-1).
- Write the brief for the exploratory run.

---

# Activity Log

## 2026-11-09T18:08:12.468Z

- **description**: 21 lines → updated (22 lines)

## 2026-11-09T18:18:02.315Z

- **description**: 22 lines → updated (23 lines)

## 2026-11-10T01:27:53.127Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-10T01:58:10.950Z

- **description**: 23 lines → updated (48 lines)

## 2026-11-10T02:09:02.980Z

- **description**: 48 lines → updated (49 lines)

## 2026-11-10T02:14:30.281Z

- **description**: 49 lines → updated (52 lines)

## 2026-11-10T02:25:49.050Z

- **description**: 52 lines → updated (79 lines)

## 2026-11-10T03:13:13.329Z

- **description**: 79 lines → updated (95 lines)

## 2026-11-10T03:13:13.374Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-10T15:02:00.745Z

- **description**: 95 lines → updated (103 lines)

## 2026-11-28T20:40:55.821Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
