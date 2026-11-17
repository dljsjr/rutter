---
title: "Audit defensive code for failures unreachable in normal usage"
status: COMPLETE
resolution: DONE
kind: TASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T18:30:44.218Z
updated_at: 2026-11-11T18:59:35.100Z
---

# Audit defensive code for failures unreachable in normal usage

Read-only whole-codebase audit by Opus 5.5 at xhigh, completed 2026-11-11. No product changes authorized or made.

Findings, ranked:
1. src/session.rs:15-16,109-146: cycle paths, visited guards and ancestor/descendant overlap detection defend against graphs the real Pi writer cannot produce. Entry creation uses unique ids and existing leaf parents, so normal links are acyclic. Six synthetic tests and sprint 3 text institutionalized the defense. Recommendation: remove the cycle/overlap machinery and revise those tests/specs. Arbitrarily hand-edited cyclic metadata could then hang, but that is not a normal producer state.
2. src/extract.rs:27-28,111-112 and src/session.rs:13,86,157: optional id/timestamp fields, empty-string fallbacks and the null-id filter conceal violations of required producer fields. Recommendation: decode required Strings once at the boundary and make invented fixtures realistic. Qualification: check real corpus for missing fields before tightening, especially old or temporary sessions. Malformed lines already disappear through type filters.
3. src/rank.rs:18-20,38,62-66 and src/search.rs:26-42: empty terms are rejected by CLI; empty corpus naturally gives no matches; a positive term frequency implies positive average length; matched indices and excluded-kind lookups are guaranteed by construction. Recommendations: remove redundant guards/fallbacks; carry checked/nonempty terms forward if the library boundary needs that invariant.
4. src/output.rs:72-77,93-102: reordering already-canonical kinds duplicates the responsibility of searched_kinds and search construction. Recommendation: render the supplied lists and test canonical ordering at its producer.

No material research-script findings. Keep real DuckDB/I/O errors, partial-line tolerance, input quoting, CLI validation, missing-session/anchor/ambiguity errors, optional content handling, and SQL/serde boundary decoding. Minor unreachable stem/arithmetic fallbacks also noted.

Coverage: all 14 Rust source files, all 10 research scripts, relevant tests, schema, design/sprint contracts, and actual local Pi writer/format sources. Reviewer ran cargo nextest run (193 passed) and temporary DuckDB probes for malformed lines, missing globs and null arguments. No real history queried. No fixes implemented.

---

# Activity Log

## 2026-11-11T18:30:44.307Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T18:30:44.393Z

- **description**: added (1 line)

## 2026-11-11T18:45:40.388Z

- **description**: 1 line → updated (11 lines)

## 2026-11-11T18:45:40.490Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T18:59:35.101Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
