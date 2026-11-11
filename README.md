# rutter

`rutter` is a DuckDB-backed CLI for searching Sandpiper session JSONL history. It aims to replace the old session-memory skill.

rutter reads the session files on every query. It never modifies them and keeps no cache. DuckDB extracts text in memory. Rust matches and ranks the results.

rutter finds evidence in raw transcripts. A memory store keeps selected typed facts. rutter does not write to the memory store.

## Build and search

The build needs Rust. Running rutter also needs the `duckdb` command, version 2.0 or later, on `PATH`.

```sh
cargo build --release
./target/release/rutter search --keyword 'compaction threshold' --limit 5
```

The default session root is `$HOME/.sandpiper/agent/sessions`. To search the included fixtures instead:

```sh
./target/release/rutter --dir fixtures/sessions search --keyword harbor
```

This prints three hits, followed by:

```text
3 matches in user, assistant.
Not searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.
```

## Search scope

Search defaults to visible user and assistant text. Each whitespace-separated keyword term must occur in a block. Matching ignores case and applies Unicode normalization. Results use BM25, a ranking method based on term frequency and block length.

`--include` replaces the default selection. `--exclude` removes kinds from that selection. Both accept comma-separated lists and repeated flags.

| Kind             | Text searched               |
| ---------------- | --------------------------- |
| `user`           | User message text           |
| `assistant`      | Visible assistant text      |
| `thinking`       | Readable assistant thinking |
| `tool_call`      | Tool names and arguments    |
| `tool_result`    | Tool result text            |
| `custom_message` | Extension message content   |

```sh
./target/release/rutter --dir fixtures/sessions search --keyword beacon --include tool_result
./target/release/rutter --dir fixtures/sessions search --keyword harbor --include all --exclude thinking
```

`all` includes these six kinds. Each search counts matching blocks in conversation kinds outside its selection. It omits the `Not searched` line when all six kinds are searched.

Hits include a session id, entry id, timestamp, kind, score and snippet. `--limit` defaults to 20 and must be positive.

## Current limits

Only keyword search and plain-text output are implemented. rutter reads `<SESSION_ROOT>/*/*.jsonl`, without sub-agent transcripts. It does not yet exclude the active session or filter by project or time.

Regex search, context retrieval, opt-in kinds, custom-type and tool-name filters, session listings and structured output remain unimplemented. The [product requirements](docs/prd.md) distinguish the available behavior from the remaining requirements.

## Documentation

- [Product requirements](docs/prd.md)
- [Search design and measurements](.sandpiper/docs/research/search-design.md)
- [Implementation status and verification](.sandpiper/docs/work-plan.md)
