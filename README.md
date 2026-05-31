# rutter

`rutter` is a DuckDB-backed CLI for exploring Sandpiper session JSONL history.

It is the durable replacement target for the old session-memory skill: same job, stronger machinery. Agents and humans use it to search old sessions, inspect compactions, find tool failures, and recover context that was not deliberately written into the memory store.

It is **not** a memory-store mirror. rutter finds and shapes evidence from raw transcripts; a memory store keeps selected typed facts with provenance.

## Current docs

- [Product requirements](docs/prd.md)
- [Implementation work plan](.sandpiper/docs/work-plan.md)

## Initial MVP shape

The first useful slice should answer:

> Given a pile of Sandpiper session logs, can an agent find the handful of chunks worth reading or turning into memory-store facts?

That means canned exploration commands come before platform breadth:

- list sessions by date, cwd, name, and compaction count
- search visible transcript text and summaries
- show context around hits
- extract compaction and branch summaries
- emit TOON/JSON for agent consumption

Raw SQL and broader analytics are still part of the product, but SQL is the power hatch, not the front door.
