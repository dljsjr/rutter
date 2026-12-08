# How rutter works

rutter helps agents recall earlier decisions and resume work from the original session files. The same files also show what happened in a session, such as why a tool call failed. The [command reference](commands.md) describes what rutter can find.

## Project records and session evidence

Notes, tasks, and docs are a good first stop. They record facts that someone chose to keep. Session files can fill in missing context: the user's exact words, the reason someone rejected an option, or the error a command printed.

A harness is the agent program, such as pi, Claude Code, or Codex. Each harness writes session files in JSONL. A JSONL file holds one JSON object per line. The objects record messages, tool calls, results, and harness state.

A tool such as `grep` can find text in those files, but each line mixes that text with unrelated fields. A tool call and its result can be on separate lines. rutter reads the structure of the files, so it can limit a search to user messages or pair tool calls with their results.

## The session files are the record

rutter reads the session files as the record of what happened. It never writes to them. It does not make a separate archive, recover deleted logs, or sync history between machines. It also does not keep memory facts. It points to evidence in the session, and the reader decides what that evidence means.

## No session cache

rutter reads the session files again for every query. A reader for each harness goes through each file line by line and extracts only the fields rutter needs. rutter ranks results as it scans and keeps no index or cached session text.

A keyword search of about 700 MB took about a third of a second on a 16 GB M4 MacBook Air. A session cache would add:

- Results that lag behind a session while an agent writes it.
- Agents that search at the same time and wait on the lock of one database file.
- Schema versions and rebuilds.

## A reader, not a database engine

The first version used the DuckDB command-line program to read the session files with SQL. A keyword search needed blocks from every kind, including those it counted but did not report as hits. Most of the time went to printing that text and parsing it again.

rutter now has its own reader for each harness and starts no other program. A keyword search of about 700 MB went from 1.6 s to 0.31 s. Its memory use dropped from more than 2 GB to less than 70 MB.

## Ranking without an index

rutter ranks keyword hits with BM25 while it reads the files. This applies to both `--keyword` and `--keyword-expr`. A full-text index ranks faster, but rutter keeps no index, so it would have to build one for every search. For user, assistant and tool-result text, that build took 53 s in one measurement.

Without an index, the match itself is cheap. rutter finds each term or phrase by searching for a substring in the block. It counts occurrences in the same pass as it matches. Unicode NFKC normalization and lowercasing take more time, so rutter spreads that work across all processor cores.

For a Boolean query, the expression decides which blocks qualify. BM25 then scores each distinct positive term or phrase that occurs in a qualifying block. Positive means that the expression uses the term or phrase under an even number of `NOT` operators, including zero. It contributes even when another branch makes the block qualify. rutter uses all selected blocks to compute ranking statistics, just as it does for keyword search.

The snippet starts near the first positive match. If a block matches without positive evidence, it gets a score of zero and its snippet starts at the beginning.

rutter doesn't rank by trigrams, the three-character sequences that let a search match words with small spelling differences. In the measurements, trigram ranking was slower, and in long tool output its best hit for one query didn't clearly contain either word of the query.

### Ranking by meaning

Semantic search scores the blocks that pass the same scope and kind filters as exact search. The Blink-8M model turns the query and each selected block into vectors, which are lists of numbers. rutter ranks the blocks by cosine similarity, a measure of how closely two vectors point in the same direction. It keeps a bounded list of results and saves no vectors or transcript text. A high score can still point to an earlier proposal rather than the final decision.

### Caching the model, not the sessions

Only semantic search loads Blink-8M. By default, rutter downloads the pinned files over HTTPS only when the cache has no verified model. It checks their checksums before it makes the complete model available to other searches. It processes queries and session text on the machine and never sends either over the network. For the cache paths and a local-only model, see [Use semantic search](../INSTALL.md#use-semantic-search).

## Filters, not classification

The first plan was to classify session content once, keep the valuable parts and drop the rest. A study of real sessions ended that plan: the type of an entry doesn't predict its value. Most tool output is noise, but some of it is exactly what a later search needs, and nothing in the file says which part.

The original files stay as they are, and the caller selects kinds at query time. A search for a past decision looks at user and assistant text, which is the default. A search for an old compiler error looks at tool results. Keyword, Boolean, and regex searches also count matches in the kinds they skip. Semantic search scores only the selected kinds.

## Leaving out the active session

The active session is the one that rutter runs in. If an agent searches its history for a topic, the first thing it finds is the question that started the search, in its own session. So rutter leaves out the active session by default. The harness names the session in an environment variable for every command that the agent runs, so rutter needs no help from the caller.

## Marks for compactions and branch summaries

When an agent's context gets too long, the harness can replace older messages with a summary. That's a compaction. A branch summary does the same for a branch of the session that the agent left. The harness keeps the original messages in the file, so a search of the summaries would find the same text again, and rutter doesn't search them.

A summary does change what the model saw. After a compaction, the model saw the summary instead of the older messages, and when an agent seems to forget something, that can be why. So `show` marks each compaction and branch summary that it passes. The mark of a compaction names the first entry that the model still saw in full.

## Separate windows in one read

When a search points to several entries, a batch can open them in one command. rutter discovers the session files once and builds one graph for each requested session. The graph records the links between entries. rutter uses the graph for every requested window in that session, then discards it.

Each window follows the same links and stops at the same forks as a single read. Merging two windows would hide which entries belong to each request, so even overlapping windows stay separate. The limits bound the number of windows and the selected entries, not the size of an entry.

## Errors for failed requests that stopped the agent

A request to the model can fail, for example because of a rate limit or a network error. A harness often tries the request again, and the second attempt often succeeds. pi records each failed attempt as a reply, so most failed replies in a pi file are attempts that a retry repaired.

rutter reads the error message of a failed request only when the request stopped the agent: no other reply follows it before the user's next message. In one large history, this rule kept 128 of 333 failed replies. An aborted reply isn't an error, because the user or the program stopped it on purpose. Claude Code and Codex retry before they record anything, so each failed request that they record stopped the agent.

## Projects without project folders

pi and Claude Code keep one folder for each working directory, so rutter selects a project by its folder name and opens no file. Codex keeps its sessions in folders by date, and the working directory is only inside each file, on its first line. So `--project` reads the first line of every Codex file. The working directory sits in the first few hundred bytes, and listing 2,000 Codex files took 0.04 s in a measurement, so this costs little. Codex also records a sub-agent beside its root session, not in a folder below it, and names the root on the same first line, so rutter reads that link at the same time.

## Failures inside script calls

Some agents run tools from inside a script: one tool call runs a JavaScript program, and the program runs commands, edits files and calls other tools. pi calls this tool `codemode`, and Codex runs all tools this way with most models. The harness records the outcome of each call inside the script. A script can catch a failed command and finish normally, so its own result can look successful while a command in it failed. rutter marks the script's result as failed when the harness recorded a failure inside it, and adds the failure text to the result. That way `tools --errors` finds the failure, and the snippet of the result ends with its text. When you want the specific call, `tools --inner` lists the records inside scripts instead. This is a separate view so it doesn't count the same work twice or change what rutter finds in conversation searches. Pi never records the inner output. Codex records output for some calls, but not a parent call ID, so rutter can only infer a link. The report keeps those differences visible.

## Output for agents

Agents are rutter's main users. Every command can print one JSON or TOON document instead of text. TOON is a compact form of JSON for language models, and it's smaller than JSON for lists of hits and sessions. rutter never picks the format from the environment, because output that changes with the caller surprises the caller.

The document and the text come from the same value inside rutter, so they can't disagree.

## One set of commands for every harness

Each harness writes its own file format, and all knowledge of a format lives in one place in the code. There, a harness reader turns each file into a shared set of rows: entries, text blocks, inner calls and session metadata. The commands read only those rows, so a new harness needs a new reader and no change to the commands.

## The skill inside the binary

The agent skill tells an agent which commands answer which questions. A skill that doesn't match the binary misleads the agent: it can show an option that the binary doesn't have, or leave out one that it does. So the build puts the skill into the binary, and `rutter skill` prints it. Every copy of the binary carries the skill that matches it, a copy from `cargo install` or a release archive included. `rutter skill install` copies that skill into the folder where an agent reads skills.

That is also why rutter ships no agent packages or plugins. A package for pi, Claude Code or Codex would deliver the skill from the repository, which follows `main`, while the user's binary follows whatever release they installed, so the two would drift apart. The user installs the binary, and `rutter skill install` gives every agent the skill that matches it.

`rutter skill install` copies the files and makes no symbolic links, because the source of the files is the binary. It also writes a manifest with a hash of each file, so that a later install, after an upgrade of the binary, can replace a copy that nobody changed. It replaces a folder that holds other files only with `--force`, because that folder can hold changes that the user made. The hash only has to notice edits, not attacks, so it is a simple 64-bit FNV-1a and adds no dependency.

## How the measurements were made

The measurements on this page come from a MacBook Air with an Apple M4 and 16 GB of memory, in November 2026. They read one history of about 700 MB in about 600 session files. Other programs were running, and the times varied by 20% to 30% from one run to the next. The memory of a process is the most physical memory that it used at once.
