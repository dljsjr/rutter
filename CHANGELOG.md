# Changelog

This file lists the changes in each release of rutter. [git-cliff](https://git-cliff.org) makes it from the commit messages. Do not edit it by hand.

## [0.15.1] - 2026-12-09

### Fixed

- Fix yanked Serde dependencies

## [0.15.0] - 2026-12-08

### Added

- Add a shared reader for batch context windows
- Add bounded show batches for evidence windows

### Changed

- Resolve exact session ids without a second nested filter

### Documentation

- Revise the skill to open known evidence first

## [0.14.0] - 2026-12-08

### Added

- Add a bounded parser for Boolean keyword queries
- Add Boolean evaluation and ranking to the shared search scanner
- Add the Boolean search selector and document its use

### Changed

- Use compiled atom ordinals directly in Boolean matching
- Name the Boolean keyword option --keyword-expr

### Documentation

- Document how to verify remembered command results
- Revise the skill and docs for quoted Boolean terms

## [0.13.0] - 2026-12-07

### Added

- Add verified acquisition of the pinned Blink-8M model
- Add bounded semantic ranking to the shared scanner
- Add semantic search and document recall from original sessions

### Fixed

- Fix first-use downloads and tighten recall guidance
- Fix musl builds by supplying the target C compiler
- Fix musl debug test linking with the Zig compiler

## [0.12.0] - 2026-12-07

### Added

- Add typed reads of Pi inner tool calls
- Add a report of the calls inside tool scripts
- Add excerpts and session order to the inner call report
- Add inner call matching on recorded output
- Add text, JSON and TOON output of the inner call report
- Add typed reads of Codex inner commands
- Add inferred parents to Codex inner commands
- Add Codex inner file changes
- Add Codex inner MCP calls
- Add Codex inner web searches
- Add a test for a Codex inner command without a turn
- Add the tools --inner view

### Changed

- Cover the scope rules and outcomes of the inner call report
- Rename the first-read record of the inner call report
- Change the layout of the Codex inner reader

### Fixed

- Fix serde_json advisories in transcript parsing

### Documentation

- Revise the skill to distinguish unavailable inner output

## [0.11.0] - 2026-12-04

### Added

- Support updating unmodified installations of the skill

### Changed

- Cross-compile the Apple silicon release on the Intel macOS runner

### Removed

- Remove the pi package and the Claude Code plugin

### Documentation

- Revise the skill for a rutter that the user installs
- Document installation in INSTALL.md, for people and agents
- Document the skill manifest, the updated outcome and the install document
- Document the fixes from the first field test of INSTALL.md
- Document the prompts of cargo binstall and the rule on startup files
- Document how to recover from a quarantined download and a stale cargo record
- Document how the show window follows what the model saw

## [0.10.0] - 2026-12-04

### Added

- Support failed nested calls in pi tool results
- Add the Codex harness and the listing of its store
- Add Codex projects and the Codex active caller
- Add a first Codex reader for the session row and the conversation text
- Add the Codex fixtures and the commands over the Codex store
- Add the Codex reference to the skill
- Add Codex reader fixtures with the tables of their blocks and tool marks
- Add test helpers for JSON documents and usage errors

### Changed

- Move the Apple silicon jobs to macos-26
- Cover pi nested calls with a fixture root and binary tests
- Make Harness::session_id give the Codex session id
- Run the tests with a Codex thread id that must not matter
- Name Codex in the help of --project and --nested
- Read the harness context of Codex messages and legacy line numbers
- Read reasoning, agent messages, tool calls and tool outputs of Codex
- Mark Codex tool results with the failures that Codex recorded
- Read Codex turn errors and compaction marks
- Test that Codex files without ordinals read every kind alike
- Name the Codex fixture tables in the contributor rules
- Make the tools result snippet cover all blocks of the result
- Test the tools and Codex commands through their JSON documents
- Test skill install through typed outcomes and a report snapshot
- Test the tools renderer and the document schemas with snapshots
- Pin the search, show and sessions text layouts with snapshots
- Name insta snapshots in the test rules
- Test CLI parsing and usage errors without matching output
- Test session directories, harnesses and tools options through documents
- Test the kind options and default kinds of show separately
- Test sessions, show and regex through their documents
- Test nested sessions and Claude Code through their documents
- Test search through its documents
- Share the TOON and runtime-error test helpers
- State the error convention: thiserror in the library, anyhow in the binary
- Replace anyhow in the library with typed thiserror errors

### Documentation

- Document the setting that requires trusted publishing
- Document Codex sessions and script tool calls
- Revise the skill from the sprint 19 field tests
- Document the result snippet over all blocks
- Describe the typed errors for contributors
- Bring the documentation and the skill up to date with sprint 19
- Document rutter in a shorter README
- Describe what rutter is for in the README, with a worked search
- Explain the design in a plainer, more personal voice
- Prune AGENTS.md and move the workflow rules into the documentation

## [0.9.0] - 2026-12-01

### Added

- Add the skill command and embed the skill in the binary
- Add the dependency policy and the changelog configuration
- Add the CI, nightly and release workflows

### Changed

- Pin the toolchain and describe the published crate
- Keep cargo-binstall off QuickInstall
- Skip the unreadable-file checks when the tests run as root
- Ship glibc and musl archives for each Linux architecture

### Documentation

- Describe the embedded skill
- Document CI, releases and the new ways to install

## [0.8.0] - 2026-11-29

### Documentation

- Say how contributions are licensed

## [0.7.2] - 2026-11-28

### Changed

- Ignore .sandpiper and point AGENTS.md at the public docs

### Removed

- Remove the rule for a private provider's Claude Code copies

### Documentation

- Describe sub-agent transcripts without naming an extension
- Explain the remaining design rationale in docs/design.md

## [0.7.1] - 2026-11-24

### Changed

- Name the matching files of an ambiguous session, and fix the sub-agent advice

## [0.7.0] - 2026-11-24

### Changed

- Read failed requests that stopped the agent as the kind error
- Count nothing as not searched in a search of opt-in kinds alone

### Documentation

- Document the error kind

## [0.6.1] - 2026-11-24

### Documentation

- Document context_edit entries in the pi skill reference

## [0.6.0] - 2026-11-24

### Changed

- Mark compaction and branch summary entries in the readers
- Print compaction and branch summary marks in show

### Documentation

- Document the show marks

## [0.5.1] - 2026-11-20

### Changed

- Consolidate the skill and move harness guidance to references

### Documentation

- Revise the skill from the sprint 15 field test

## [0.5.0] - 2026-11-20

### Added

- Add project patterns and exclusions

### Changed

- Include call IDs in tools rows

## [0.4.1] - 2026-11-20

### Documentation

- Revise the skill from the sprint 14 field test

## [0.4.0] - 2026-11-20

### Changed

- Migrate the Trail configuration to version 3
- Filter tool calls and results separately, and print them in full

## [0.3.1] - 2026-11-20

### Documentation

- Revise the skill from the sprint 13 field test

## [0.3.0] - 2026-11-20

### Changed

- Mark tool calls and results in the harness readers
- List tool calls and their failures with rutter tools

## [0.2.1] - 2026-11-19

### Changed

- Teach the skill to inspect sessions, not only recall them

### Documentation

- Revise the skill from the sprint 12 field test

## [0.2.0] - 2026-11-19

### Added

- Add the rutter companion skill

### Changed

- Start rutter with a README and agent guidelines
- Search session text by keyword with BM25 ranking
- Filter searches by conversation kind
- Show the linked context around a search hit
- Scope searches by project, session and time
- Read a flat session directory with --session-dir
- List sessions and where each one ends
- Read Claude Code sessions through a harness seam
- Detect the harness and the active sessions from the caller
- Print every command as versioned JSON or TOON
- Package rutter for pi and Claude Code
- Rename --include to --kinds and describe every option in the help text
- Search nested session files such as sub-agent transcripts
- Separate the install and develop paths for the package
- Prepare the repository for GitHub
- Follow pi session source precedence from the caller environment
- Share one scrubbed test command and harden the test tooling
- Build one report row for search and sessions
- Resolve default sources and active callers in the harness
- Prepare session file queries at the DuckDB boundary
- Read pi session rows with Rust
- Rank in two steps: per-block counts, merged statistics, score
- Read Claude Code string and list text blocks in Rust
- Group Claude Code reply and result rows in file order
- Finish Claude Code session rows and port table checks to Rust
- Resolve Claude Code entry parents after reading the file
- Read sessions and show context with the Rust readers
- Stream search blocks and read snippets after ranking
- Read summaries and search snippets across files in parallel
- Search session blocks with regular expressions
- Give regex search its own workflow in the skill
- Keep the skill free of local setup names
- Move the Trail configuration to .trail/config.json
- Print the package version with --version and -V
- Select block kinds in show and count only matching entries

### Removed

- Remove unreachable defensive code
- Remove the SQL readers and runtime dependency

### Fixed

- Fix the defects found in the sprint 9 review

### Documentation

- Correct the documentation to the no-cache design
- Reorganize and rewrite the documentation for a public repository
- Revise the skill from the field tests
- Revise the skill from the second round of field tests
- Revise the skill from the third round of field tests
- Say in the skill that a cwd is not always the project

[0.15.1]: https://github.com/dljsjr/rutter/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/dljsjr/rutter/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/dljsjr/rutter/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/dljsjr/rutter/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/dljsjr/rutter/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/dljsjr/rutter/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/dljsjr/rutter/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/dljsjr/rutter/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/dljsjr/rutter/compare/v0.7.2...v0.8.0
[0.7.2]: https://github.com/dljsjr/rutter/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/dljsjr/rutter/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/dljsjr/rutter/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/dljsjr/rutter/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/dljsjr/rutter/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/dljsjr/rutter/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/dljsjr/rutter/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/dljsjr/rutter/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/dljsjr/rutter/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/dljsjr/rutter/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/dljsjr/rutter/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/dljsjr/rutter/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/dljsjr/rutter/tree/v0.2.0
