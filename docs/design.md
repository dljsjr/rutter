# How rutter works

rutter answers one type of question: what happened in a past agent session? This page explains the choices behind its design. The [command reference](commands.md) describes the behavior itself.

## The session files are the record

Coding agents write every session to a JSONL file: one JSON object for each message, tool call, tool result and piece of harness state. A harness is the agent program, such as pi or Claude Code. These files hold the evidence of past work. Examples are the words of a prompt, the reason for a decision, and the error that a command printed. The files hold this evidence even when nobody wrote it down anywhere else.

rutter treats the files as the only source of truth. It reads them and never writes to them. It does not copy them into a database, and it does not decide which parts to keep. A tool that stores selected facts, such as the memory store of an agent, does a different job. rutter finds the evidence, and another tool can keep what matters.

## No cache

rutter reads the session files again for every command. A reader for each harness reads each file line by line, takes only the fields that rutter needs, and extracts the text. rutter then normalizes, matches and ranks that text.

A scan of a large history is fast. In a measurement on one computer, rutter searched about 700 MB of session files in about a third of a second. At that speed, a cache brings only its costs:

- Results lag behind a session while an agent writes it.
- Several agents that search at the same time compete for the lock of one database file.
- A cache needs schema versions and rebuilds.

Without a cache, there is no saved search index. Thus rutter ranks the matches at scan time. The same measurements showed that this cost is affordable.

## A reader, not a database engine

The first version of rutter used the DuckDB command-line program to read the session files with SQL. The work did not suit a database engine. A search sends out every block of text, because it also counts the matches in the kinds that it does not search. Most of the time went to printing that text and reading it again.

rutter now has its own reader for each harness. The reader reads one file at a time, line by line, and keeps a block of text only while it matches it. In one measurement, a search of about 700 MB of session files took 0.31 s in place of 1.6 s. The memory that it used went from more than 2 GB to less than 70 MB. rutter also starts no other program, so the rutter binary is all that it needs.

## Ranking without an index

rutter ranks keyword hits with BM25 while it reads the files. A full-text index ranks faster, but rutter keeps no index, so it must build the index again for each search. For user, assistant and tool-result text, the build took 53 s in one measurement.

Without an index, the match itself costs little. Each term must occur in a block as a substring, and rutter counts the terms for BM25 in the same pass. The normalization of the text to lowercase NFKC form costs more, so rutter does this work on all processor cores.

rutter does not rank by three-character sequences, which can match words with small spelling differences. In the measurements, that ranking was slower. In long tool output, its best hit for one query did not clearly contain either word of the query.

## Filters, not classification

The first plan was to classify session content once, keep the valuable parts and drop the rest. A study of real sessions showed that the type of an entry does not predict its value. Most tool output is noise. But some of it is exactly what a later search needs, and no flag in the file marks which part.

Thus rutter keeps everything, and the caller selects with filters at query time. A search for a past decision looks at user and assistant text, which is the default. A search for a past compiler error looks at tool results. Each search also counts the matches in the kinds of text that it did not search. Thus an empty result does not look like "never discussed".

## Leaving out the active session

The active session is the session that rutter runs in. If an agent searches its history for a topic, it finds the question that started the search. That question is in its own session. For this reason, rutter leaves out the active session by default. The harness names the session in an environment variable for every command that the agent runs. Thus rutter needs no help from the caller.

## Marks for compactions and branch summaries

When the context of an agent becomes too long, the harness can replace older messages with a summary. This is a compaction. A branch summary is the same for a branch of the session that the agent left. The harness keeps the original messages in the file. Thus a search of the summaries finds the same text as a search of the conversation, and rutter does not search them.

A summary changes what the model saw. After a compaction, the model saw the summary in place of the older messages. When an agent seems to forget something, this change can be the cause. Thus `show` marks each compaction and branch summary that it passes. The mark of a compaction names the first entry that the model still saw in full.

## Errors for failed requests that stopped the agent

A request to the model can fail, for example because of a rate limit or a network error. A harness often tries the request again, and the second attempt often succeeds. pi records each failed attempt as a reply, so most failed replies in a pi file are attempts that a retry repaired.

rutter reads the error message of a failed request only when the request stopped the agent: no other reply follows it before the next message of the user. In one large history, this rule kept 128 of 333 failed replies. An aborted reply is not an error, because the user or the program stopped it. Claude Code and Codex try a request again before they record anything, so each failed request that they record stopped the agent.

## Projects without project folders

pi and Claude Code keep one folder for each working directory, so rutter selects a project by its folder name and opens no file. Codex keeps its sessions in folders by date. The working directory is only inside each file, in its first line. Thus `--project` reads the first line of every Codex file. The working directory comes in the first few hundred bytes, and in a measurement the listing of 2,000 Codex files took 0.04 s, so this costs little. Codex also records a sub-agent beside its root session, not below it, and names the root in the same first line, so rutter reads that link at the same time.

## Failures inside script calls

Some agents run tools from inside a script: one tool call runs a JavaScript program, and the program runs commands, edits files and calls other tools. pi calls this tool `codemode`, and Codex runs all tools this way with most models. The harness records the outcome of each call inside the script. A script can catch a failed command and finish normally, so the script's own result can look successful while a command in it failed. rutter marks the result of the script as failed when the harness recorded a failure inside it, and adds the failure text to the result. Thus `tools --errors` finds the failure, and the snippet of the result ends with its text. The calls inside a script are not rows of their own, because pi records their arguments but not their results.

## Output for agents

Agents are the main users of rutter. Each command can print one JSON or TOON document instead of text. TOON is a compact form of JSON for language models. It is smaller than JSON for lists of hits and sessions. rutter never chooses the format from the environment, because output that changes with the caller surprises the caller.

The document and the text come from the same value inside rutter, so they cannot disagree.

## One set of commands for every harness

Each harness writes its own file format. All knowledge of a format is in one place in the code. There, a harness reader turns each file into rows of three shared kinds: entries, text blocks and the session. The commands read only those rows. A new harness therefore needs a new reader and no change to the commands.

## The skill inside the binary

The agent skill tells an agent which commands answer which questions. A skill that does not match the binary misleads the agent. It can show an option that the binary does not have, or leave out an option that the binary has. Thus the build puts the skill into the binary, and `rutter skill` prints it. Each copy of the binary carries the skill that matches it, also a copy from `cargo install` or from a release archive. `rutter skill install` copies that skill into the folder where an agent reads skills.

The pi package and the Claude Code plugin still install the skill from the repository on their own. They build the binary from the same checkout, so the skill and the binary match. When the skill changes, `scripts/setup.sh` builds the binary again, so the copy inside the binary stays current.

`rutter skill install` copies the files and does not make symbolic links, because the source of the files is the binary. It replaces a folder with other files only with `--force`, because that folder can hold changes that the user made.

## How the measurements were made

The measurements on this page come from a MacBook Air with an Apple M4 and 16 GB of memory, in November 2026. They read one history of about 700 MB in about 600 session files. Other programs were running, and the times changed by 20% to 30% from one run to the next. The memory of a process is the largest amount of physical memory that it used.
