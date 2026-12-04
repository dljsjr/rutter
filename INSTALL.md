# Install rutter

rutter is one binary, and the binary carries the skill that tells agents how to use it. You install it in two steps: install the binary, then copy its skill to the folders where your agents read skills. rutter runs on macOS and Linux.

This guide is written so that an agent can follow it too. To have your agent set rutter up, paste this into it:

```text
Read https://raw.githubusercontent.com/dljsjr/rutter/main/INSTALL.md and set up rutter for me.
```

## If you are an agent

- Do the steps in order, and do each check.
- Show the user each command before you run it. Ask before you install software or write outside the current project.
- If a check fails, stop and tell the user what failed. Never skip a checksum that does not match.
- Use only the sources in this guide: crates.io and the releases of `github.com/dljsjr/rutter`.

## Steps

1. Find out whether rutter is installed:

   ```sh
   rutter --version
   ```

   If it prints a version, rutter is installed. To update it, do the next steps anyway: each install method replaces the old binary.

2. Select a way to install, from the tools on the computer:

   | If this command works | Install with                                                               |
   | --------------------- | -------------------------------------------------------------------------- |
   | `cargo binstall -V`   | `cargo binstall rutter`, which downloads a release binary                  |
   | `cargo --version`     | `cargo install rutter --locked`, which builds rutter                       |
   | Neither of them       | A release archive, as [the next section](#install-a-release-archive) shows |

   `cargo install` needs Rust 1.100 or later and takes a few minutes. Both cargo commands put the binary in `~/.cargo/bin`.

3. Install, then make sure that the new binary runs:

   ```sh
   rutter --version
   ```

   If the shell does not find `rutter`, add the folder of the binary, such as `~/.cargo/bin` or `~/.local/bin`, to `PATH`.

4. Copy the skill for the agents that you use:

   ```sh
   rutter skill install --global --agent agents --agent claude-code
   ```

   `--agent agents` writes `~/.agents/skills/rutter/`, which pi, Sandpiper, Codex, Cursor, Copilot and other agents read. `--agent claude-code` writes `~/.claude/skills/rutter/` for Claude Code, which reads only its own folder. Leave out the one that you do not need. Without `--global`, rutter writes the skill into the current project instead.

5. Make sure that the skill is in place. The command prints one line for each folder, with `installed`, `updated` or `unchanged`. A new agent session then finds the skill. To try it, ask the agent "Where did we leave off on this project?"

## Install a release archive

Each [release](https://github.com/dljsjr/rutter/releases) has one archive for each platform, and a `.sha256` file for each archive. Select the target for your computer from the output of `uname -sm`:

| `uname -sm`            | Target                                                       |
| ---------------------- | ------------------------------------------------------------ |
| `Darwin arm64`         | `aarch64-apple-darwin`                                       |
| `Darwin x86_64`        | `x86_64-apple-darwin`                                        |
| `Linux x86_64`         | `x86_64-unknown-linux-gnu`, or `x86_64-unknown-linux-musl`   |
| `Linux aarch64`        | `aarch64-unknown-linux-gnu`, or `aarch64-unknown-linux-musl` |
| `Linux i686` or `i386` | `i686-unknown-linux-gnu`, or `i686-unknown-linux-musl`       |

On Linux, if `uname -m` prints `x86_64` but `getconf LONG_BIT` prints `32`, the system is 32-bit: use an `i686` target. Each Linux processor has two builds:

- The glibc build is for most distributions. It needs glibc 2.35 or later, which Ubuntu 22.04, Debian 12, Fedora 36 and their later versions have. `ldd --version` shows the version of glibc.
- The musl build is static, so it runs on every distribution, Alpine Linux and older glibc included. A command can take up to three times as long as with the glibc build.

In the commands below, replace `<VERSION>` with the latest version, which the [latest release](https://github.com/dljsjr/rutter/releases/latest) names, without its `v`. Replace `<TARGET>` with your target.

1. Download the archive and its checksum file. Use `curl` or the GitHub CLI, not a web browser: on macOS, a binary that a browser downloaded can be stopped from running, because Apple did not notarize it.

   ```sh
   curl -fLO https://github.com/dljsjr/rutter/releases/download/v<VERSION>/rutter-<VERSION>-<TARGET>.tar.gz
   curl -fLO https://github.com/dljsjr/rutter/releases/download/v<VERSION>/rutter-<VERSION>-<TARGET>.tar.gz.sha256
   ```

2. Make sure that the archive is not damaged. The command must print `OK`:

   ```sh
   shasum -a 256 --check rutter-<VERSION>-<TARGET>.tar.gz.sha256
   ```

3. If the GitHub CLI is installed, also make sure that the release workflow of rutter built the archive:

   ```sh
   gh attestation verify rutter-<VERSION>-<TARGET>.tar.gz --repo dljsjr/rutter
   ```

4. Extract the archive, and copy the binary into a folder on `PATH`, such as `~/.local/bin`:

   ```sh
   tar -xzf rutter-<VERSION>-<TARGET>.tar.gz
   mkdir -p ~/.local/bin
   cp rutter-<VERSION>-<TARGET>/rutter ~/.local/bin/
   ```

Then continue with step 3 of [Steps](#steps).

## Notes on cargo-binstall

On Linux, `cargo binstall rutter` installs the glibc build if the system has glibc, and the musl build if it does not. It does not compare the version of glibc. If the glibc is older than 2.35, select the musl build of your processor:

```sh
cargo binstall rutter --targets x86_64-unknown-linux-musl
```

If no archive matches the platform, cargo-binstall builds rutter from source. rutter turns off QuickInstall, the third-party binaries that cargo-binstall can also use.

## Update rutter

Install the new version with the method that you used, then copy its skill again:

```sh
rutter skill install --global --agent agents --agent claude-code
```

rutter replaces a copy of the skill that nobody changed and reports `updated`. If you edited your copy, rutter stops and names the folder. To replace your edited copy, add `--force`.

## Remove rutter

1. Remove the binary: `cargo uninstall rutter` for the cargo methods, or delete the file that you copied for an archive.
2. Delete the skill folders, such as `~/.agents/skills/rutter/` and `~/.claude/skills/rutter/`.

## Install from a clone

To install the code of the default branch, build rutter from a clone:

```sh
git clone https://github.com/dljsjr/rutter
cd rutter
cargo install --path . --locked
```

The installed copy does not change when the clone changes. After you pull changes, run `cargo install --path . --locked` again, then copy the skill again. [Contributing](docs/contributing.md#try-a-change-in-an-agent-session) shows how to try a change in an agent session.
