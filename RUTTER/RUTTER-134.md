---
title: "Gate releases at tag creation instead of a crates.io approval"
status: NOT STARTED
kind: TASK
priority: LOW
assignee: UNASSIGNED
reporter: USER
created_at: 2026-12-04T17:26:53.441Z
updated_at: 2026-12-04T17:26:53.441Z
---

# Gate releases at tag creation instead of a crates.io approval

Doug (2026-12-04): pushing a release tag should do the whole release, with no human step in the run (12-factor spirit). Today the 'Publish to crates.io' job waits for Doug's approval in the 'release' environment, because a crates.io version is permanent and the agent bot can push v* tags. Kept for now.

Goal: move the human gate to the creation of the v* tag, then remove the required reviewer from the 'release' environment. Keep the environment itself: the crates.io trusted publisher is bound to it, and it allows only v* tags.

Options to evaluate:
- Ruleset on refs/tags/v* with a creation rule and a bypass list that leaves out the agent bot.
- Signed tags: the release workflow verifies that the tag is signed by an allowed key before it builds or publishes.
- A separate release identity (a GitHub App or a workflow_dispatch run by Doug) as the only actor that may create v* tags.

Update docs/releasing.md (steps 7-8 and 'Set up the repository once') with the change.
