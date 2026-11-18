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

## Filters, not classification

The first plan was to classify session content once, keep the valuable parts and drop the rest. A study of real sessions showed that the type of an entry does not predict its value. Most tool output is noise. But some of it is exactly what a later search needs, and no flag in the file marks which part.

Thus rutter keeps everything, and the caller selects with filters at query time. A search for a past decision looks at user and assistant text, which is the default. A search for a past compiler error looks at tool results. Each search also counts the matches in the kinds of text that it did not search. Thus an empty result does not look like "never discussed".

## Leaving out the active session

The active session is the session that rutter runs in. If an agent searches its history for a topic, it finds the question that started the search. That question is in its own session. For this reason, rutter leaves out the active session by default. The harness names the session in an environment variable for every command that the agent runs. Thus rutter needs no help from the caller.

## Output for agents

Agents are the main users of rutter. Each command can print one JSON or TOON document instead of text. TOON is a compact form of JSON for language models. It is smaller than JSON for lists of hits and sessions. rutter never chooses the format from the environment, because output that changes with the caller surprises the caller.

The document and the text come from the same value inside rutter, so they cannot disagree.

## One set of commands for every harness

Each harness writes its own file format. All knowledge of a format is in one place in the code. There, a harness reader turns each file into rows of three shared kinds: entries, text blocks and the session. The commands read only those rows. A new harness therefore needs a new reader and no change to the commands.
