---
title: "Census and classify session JSONL shapes"
status: COMPLETE
resolution: WONTFIX
kind: TASK
priority: HIGH
assignee: AGENT
reporter: USER
created_at: 2026-11-09T17:48:35.373Z
updated_at: 2026-11-28T20:40:55.954Z
---

# Census and classify session JSONL shapes

Survey the real Sandpiper session corpus and have independent classifiers judge, from raw data, what looks like useful retrievable content and what looks like noise. Do this before any more design or implementation work.

## Why this comes first

The PRD and work plan were bootstrapped on 2026-05-31. Since then the session format, the extensions writing to it, and our understanding of what agents find valuable have all moved. The census and classification results feed a deliberate revisit of `docs/prd.md` and `.sandpiper/docs/work-plan.md`. Treat both docs as stale hypotheses until that revisit happens.

## Decisions

- **No relevance pre-filtering (2026-11-09).** Classifiers look at raw data. We do not decide in advance which shapes, roles, or tools are noise. Any grouping or sampling done before classification must be mechanical (structure, randomness, size bounds), never a judgment about value. Classifier prompts must not carry our hypotheses about what is noise.
- **Two classification runs (2026-11-09).** First run: a curated, seeded sample shared by all classifiers. Second run: classifiers explore the corpus with their own tools. The curated run comes first.
- **Batching (2026-11-09).** Classifiers may run in small batches, each on a fresh sub-agent. The smallest context window bounds batch size, not total sample size. We still do not classify the whole corpus.
- **Fling sub-agent transcripts are excluded from classification (2026-11-09).** The census still counts them and records their parent session, so the PRD revisit can decide whether rutter indexes them. This also keeps our own classifier sessions out of later census runs.

## Scope

In scope: the census, the classifier input sample, the classifier output schema, the classifier prompts, running both classification runs, and reconciling their outputs.

Out of scope until the PRD revisit: fixtures, DuckDB schema, materializer, CLI commands.

## Classification approach

Three sub-agents (fling) classify independently as first-pass classifiers. Each uses a different model and thinking level for variety of opinion:

| Model | Model id | Thinking |
|---|---|---|
| Haiku 5.5 | `claude-haiku-5-5` | medium |
| Sonnet 5.5 | `claude-sonnet-5-5` | low |
| GPT-6 Luna | `openai-codex/gpt-6-luna` | high |

Their system prompts embed a JSON schema for output. There is no structured-output mode, so outputs must be validated against the schema after the run.

GPT-6 Luna has a 272k context window; the Claude models have 1M. Size batches for the smallest window.

## Starting facts (2026-11-09 orientation)

- Format spec: Pi `docs/session-format.md` and `docs/message-types.md` under `node_modules/@earendil-works/pi-coding-agent` in sandpiper-ai.
- Corpus: `~/.sandpiper/agent/sessions`, all header version 3. Top-level sessions live at `<cwd-dir>/*.jsonl`.
- Census of 2026-11-09 (`.sandpiper/census/2026-11-09/`, ignored): 620 files, 158,036 entries, no malformed lines, 88 distinct shapes. By scope: 311 sessions (144,308 entries, 561 MB), 250 temp-dir test sessions (2,505 entries, 5.2 MB), 59 sub-agent transcripts (11,223 entries, 56 MB).
- In session scope by bytes: tool results 288 MB, assistant messages 238 MB, `custom` 12 MB, compactions 8 MB, `custom_message` 7 MB, system messages 3.7 MB, user messages 2.9 MB.
- Fling sub-agent transcripts live under a `subagents/` path segment: `<cwd-dir>/<parent-session>/subagents/*.jsonl` (current layout) or `<cwd-dir>/subagents/<name>/*.jsonl` (older). Parent sessions record each child in `custom` entries with `customType` `fling-agent`, including `sessionFile` and `parentSessionFile`.
- The `read-session-memories` script globs `*/*.jsonl`, so it has never searched sub-agent transcripts.
- A naive DuckDB `read_json_auto` over the whole corpus ran out of memory at 12.7 GB.
- Branching (orientation estimate, not from the census): about 14 sessions branch; 5 contain `branch_summary`; 1 forked header.
- Shapes not in the PRD data model: `custom`, `context_edit`, `model_change`, `thinking_level_change`, `label`, system-role messages with `sections`, `bashExecution`, `tool_reference` content blocks.
- Most assistant turns already ran on OpenAI or Anthropic providers.

## Prior art

Codex history-notes extension: `.sandpiper/docs/research/codex-history-notes.md`.

## Status (2026-11-10)

- Done: census and token counts (RUTTER-2), schema (RUTTER-3), classifier prompts and the curated run (RUTTER-4). 39 valid runs over 1,082 entries.
- Set aside: reconciling the classifiers' judgments and rules, rerunning GPT-6 Luna, and the exploratory run. On 2026-11-10 the design moved to query-time filters, which do not need a value classification. This task has not been closed.
- Findings for the PRD revisit: `.sandpiper/docs/research/search-design.md`.

## Acceptance

- Census and curated sample are reproducible from the real corpus.
- All three classifiers ran against the same curated sample; every output validates against the schema.
- The exploratory run completed with the same schema.
- A reconciled classification records agreement and disagreement between classifiers and between runs.
- Findings that challenge the PRD or work plan are listed for the revisit.

---

# Activity Log

## 2026-11-09T18:08:12.292Z

- **description**: 40 lines → updated (49 lines)

## 2026-11-09T18:18:02.181Z

- **description**: 49 lines → updated (55 lines)

## 2026-11-09T20:59:34.601Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-09T21:05:32.630Z

- **description**: 55 lines → updated (57 lines)

## 2026-11-10T03:13:13.526Z

- **description**: 57 lines → updated (62 lines)

## 2026-11-10T22:27:19.573Z

- **description**: 62 lines → updated (63 lines)

## 2026-11-28T20:40:55.954Z

- **status**: IN PROGRESS → COMPLETE
- **resolution**: UNRESOLVED → WONTFIX
