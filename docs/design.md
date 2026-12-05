# How rutter works

rutter answers one kind of question: what happened in a past agent session? This page explains why it's built the way it is. The [command reference](commands.md) describes what it does.

## Between memory files and RAG

Agents already have ways to remember. Memory files such as Claude Code's `MEMORY.md`, and notes such as an [Agent Journal](https://github.com/dljsjr/agent-journal), are useful and worth reading first. But they hold only what someone decided to write down, and they often miss the context that turns out to matter later: the user's exact words, the option that was rejected and why, the error that a command printed.

The full record is already on disk. Each harness, the agent program such as pi, Claude Code or Codex, writes every session to a JSONL file: one JSON object for each message, tool call, tool result and piece of harness state.

You can grep those files, and for a quick look that works. It gets clumsy once you need to narrow the search. Each line mixes the text with the JSON around it, so a grep cannot tell something the user said from a tool result or a later message that quotes it. Following a failure across one tool's calls means pairing each call with its result, and those are separate lines that grep cannot join.

At the other end, retrieval-augmented generation (RAG) can find a passage by its meaning instead of its words. It also needs an embedding model, a chunking strategy that suits session transcripts, and an index to keep in step with files that agents are still writing.

rutter sits between the two. It knows the structure of each harness's files, so it can search only what the user said, or list only the failed calls of one tool, and it needs nothing but the files themselves.

## The session files are the record

rutter treats the session files as the only source of truth. It reads them and never writes to them. It doesn't copy them into a database, and it doesn't decide which parts to keep. A memory store that keeps selected facts does a different job, and the two work well together: rutter finds the evidence, and the memory store keeps what matters.

## No cache

rutter reads the session files again for every command. A reader for each harness goes through each file line by line, takes only the fields that rutter needs, and extracts the text. rutter then normalizes, matches and ranks that text.

That turns out to be fast enough that a cache would cost more than it saves. On a 16 GB M4 MacBook Air, rutter searches about 700 MB of session files in about a third of a second. A cache would bring:

- Results that lag behind a session while an agent writes it.
- Agents that search at the same time and wait on the lock of one database file.
- Schema versions and rebuilds.

Without a cache there's no saved search index either, so rutter ranks the matches while it scans. The same measurements showed that this is affordable.

## A reader, not a database engine

The first version of rutter used the DuckDB command-line program to read the session files with SQL. It was the wrong tool for the job. A search sends out every block of text, because it also counts the matches in the kinds that it doesn't search, and most of the time went to printing that text and parsing it again.

rutter now has its own reader for each harness. The reader goes through one file at a time, line by line, and holds a block of text only while it checks it for a match. A search of about 700 MB went from 1.6 s to 0.31 s, and its memory use from more than 2 GB to less than 70 MB. rutter starts no other program and makes no network connections, so the binary is all it needs.

## Ranking without an index

rutter ranks keyword hits with BM25 while it reads the files. A full-text index ranks faster, but rutter keeps no index, so it would have to build one for every search. For user, assistant and tool-result text, that build took 53 s in one measurement.

Without an index, the match itself is cheap. Each term must occur in a block as a substring, and rutter counts the terms for BM25 in the same pass. Normalizing the text to lowercase NFKC form costs more, so rutter spreads that work across all processor cores.

rutter doesn't rank by trigrams, the three-character sequences that let a search match words with small spelling differences. In the measurements, trigram ranking was slower, and in long tool output its best hit for one query didn't clearly contain either word of the query.

## Filters, not classification

The first plan was to classify session content once, keep the valuable parts and drop the rest. A study of real sessions ended that plan: the type of an entry doesn't predict its value. Most tool output is noise, but some of it is exactly what a later search needs, and nothing in the file says which part.

So rutter keeps everything, and the caller selects with filters at query time. A search for a past decision looks at user and assistant text, which is the default. A search for an old compiler error looks at tool results. Every search also counts the matches in the kinds of text that it skipped, so an empty result doesn't look like "never discussed".

## Leaving out the active session

The active session is the one that rutter runs in. If an agent searches its history for a topic, the first thing it finds is the question that started the search, in its own session. So rutter leaves out the active session by default. The harness names the session in an environment variable for every command that the agent runs, so rutter needs no help from the caller.

## Marks for compactions and branch summaries

When an agent's context gets too long, the harness can replace older messages with a summary. That's a compaction. A branch summary does the same for a branch of the session that the agent left. The harness keeps the original messages in the file, so a search of the summaries would find the same text again, and rutter doesn't search them.

A summary does change what the model saw. After a compaction, the model saw the summary instead of the older messages, and when an agent seems to forget something, that can be why. So `show` marks each compaction and branch summary that it passes. The mark of a compaction names the first entry that the model still saw in full.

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
