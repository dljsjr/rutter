# Codex

Read this when Codex runs you, or when you read Codex sessions with `--harness codex`.

## The store

`--harness codex` reads the Codex home: `$CODEX_HOME`, or `~/.codex`. Inside Codex, rutter reads this store by default, because Codex sets `CODEX_THREAD_ID` for its commands. Codex does not set `AI_AGENT`, and it passes on one that it inherited: when Codex runs inside pi, pass `--harness codex`.

Sessions are in `sessions/YYYY/MM/DD/rollout-<TIME>-<THREAD_ID>.jsonl`, and archived sessions in `archived_sessions/`. rutter reads both, and the compressed `.jsonl.zst` copies. There are no project folders: `--project` matches the working directory where the session started, which the first line of the file records.

## Your own session

Codex sets `CODEX_THREAD_ID` for every command. Name your own session with `--session "$CODEX_THREAD_ID"`.

- A rewind writes a new file for the same thread, with the id `<THREAD_ID>_<ROLLOUT_ID>`. While you run, rutter leaves out every file of your thread.
- A sub-agent's id is `<ROOT_ID>/<THREAD_ID>`, and `CODEX_SESSION_ID` names the root. In a sub-agent, use `--session "$CODEX_SESSION_ID/$CODEX_THREAD_ID"`.

## What the sessions hold

- **Code mode.** With most models, every tool call is one `exec` call whose argument is a JavaScript script. The script runs shell commands (`tools.exec_command`), patches, web searches and MCP tools. `tools` shows one row per `exec` call. To find the individual shell command, use `rutter tools --inner --tool exec_command --call 'cargo test'`. The inner report also reads file changes, MCP calls and web searches. Older sessions without completion records give no inner rows. Read the outer script in that case.
- **Failures in code mode.** A result is marked failed when a command, a patch or an MCP call inside the script failed, also when the script caught the failure and its output says `Script completed`, or when the script stopped and Codex wrote `Script failed`. `--full` prints the failure text of each failed call after the output of the script. Codex versions before 0.147 recorded no outcome for shell commands, so their scripts are not marked.
- **Output headers.** The output of a script starts with Codex's header: `Script completed`, `Script failed` or `Script running with cell ID N`. The snippet of a `tools` row starts with that header and ends with the end of the result, which is the failure text when an inner call failed. Use `--full` for the whole result.
- AGENTS.md, the environment context, hook output and the note after an interrupt are `custom_message`, and so are messages between agents.
- Thinking is a short summary. Codex writes one only when the model reasoned and summaries were on.
- `error` is the error of a request that stopped the agent. Codex writes it since version 0.147. Older versions printed such errors only in the terminal: a session with a user message and no reply can be one.
- **Forks and rewinds are separate sessions.** `show` of a fork or a rewind starts where its file starts. The conversation before it is in the file of the original thread: find it with `sessions` in the same project.

## Imported sessions

The Codex desktop app can import Claude Code sessions as Codex sessions. Count such a session once, from the Claude Code store, unless the copy is the only record. An imported session:

- has its tool calls and results as text inside the assistant's replies, starting with `[external_agent_tool_call: NAME]` and `[external_agent_tool_result]`, so `tools` finds none, and a search of `assistant` text finds tool output;
- has the time of the import on every line, so its dates in `sessions` and `--since` are the day of the import, not the day of the work.

## The session file

Each line is one JSON object with `timestamp`, `type` and `payload`, and `ordinal` in files of Codex 0.147 and later. An entry id from rutter is the `ordinal`, or the line number from 1 when there is none. Your own file is the file under `sessions/` whose name holds `$CODEX_THREAD_ID`. A session that is still running can end with a partial line: skip a line that does not parse.

| `type`          | Content                                                                                                                                                                                                                                                               |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `session_meta`  | The first line: `id` (the thread), `session_id` (the root thread), `cwd`, `cli_version`, `source`, `forked_from_id` and `history_base` for a fork or a rewind, and the system prompt                                                                                  |
| `response_item` | What the model saw: `message` (role `user`, `assistant` or `developer`), `reasoning`, `custom_tool_call` and `custom_tool_call_output` (the `exec` call and its output), `function_call` and `function_call_output`, `agent_message`                                  |
| `event_msg`     | Events: copies of the user and assistant text, `task_started`, `task_complete` (with `error` for a failed request), `turn_aborted`, `token_count`, and `item_completed` with the outcome of each inner call, such as `CommandExecution` with `exit_code` and `status` |
| `compacted`     | A compaction: from here the model sees `replacement_history` in place of the earlier conversation                                                                                                                                                                     |

Other types hold settings and state: `turn_context`, `world_state`, `thread_settings_applied` and `token_usage_record`. In code mode, a completion record has its own `exec-<UUID>` ID, not the parent call ID. It can appear after the script or turn ends. `tools --inner` links it only when its recorded start time fits one script in its turn. The link is inferred. If there is no link, the call still appears.
