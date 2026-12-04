---
title: "Apple silicon builds starve for GitHub macOS runners"
status: COMPLETE
resolution: DONE
kind: BUG
priority: MEDIUM
assignee: UNASSIGNED
reporter: AGENT
created_at: 2026-12-04T17:45:45.207Z
updated_at: 2026-12-04T23:35:40.943Z
---

# Apple silicon builds starve for GitHub macOS runners

The aarch64-apple-darwin job waits for a hosted macOS arm64 runner and GitHub cancels it after about 15 minutes without one. Seen in the 0.9.0 release (run 46764278205), nightly 46496231728, and the 0.10.0 release (run 47386112009, attempt 1); moving from macos-15 to macos-26 did not help. Doug reports GitHub-wide macOS capacity problems for about a month (2026-11 to 2026-12). Rerunning the failed jobs works when a runner frees up.

Options discussed 2026-12-04:
- Keep rerunning (current).
- Cross-compile aarch64-apple-darwin on the macos-15-intel runner, and test it natively only when an arm64 runner is available (nightly), or on the maintainer's machine.
- Self-hosted runner on the maintainer's laptop: argued against for a public repository (fork pull requests can target any runner label of a personal repository, the release binary would come from an unisolated machine while the attestation names the GitHub workflow, and the laptop must be awake).

Matters more once the agent packages download release archives (the next sprint).

---

# Activity Log

## 2026-12-04T23:35:40.786Z

- **status**: NOT STARTED → NEEDS REVIEW

## 2026-12-04T23:35:40.943Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
