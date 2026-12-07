# Install rutter

rutter is one binary, and the binary carries the skill that tells agents how to use it. You install it in two steps: install the binary, then copy its skill to the folders where your agents read skills. rutter runs on macOS and Linux.

This guide is written so that an agent can follow it too. To have your agent set rutter up, paste this into it:

```text
Read https://raw.githubusercontent.com/dljsjr/rutter/main/INSTALL.md and set up rutter for me.
```

## If you are an agent

- Do the steps in order, and do each check.
- Show the user each command before you run it. Ask before you install software, change a startup file of the shell, or write anything else outside the current project.
- A command that is not found in steps 1 and 2 is an answer, not a failure: it selects the way to install. A failure is a checksum or an attestation that does not match, an install command that fails, or a binary that does not run afterwards. If one happens, stop and tell the user what failed. Never skip a checksum that does not match.
- Use only the sources in these steps to install the binary: crates.io and the releases of `github.com/dljsjr/rutter`.

## Steps

1. Find out whether rutter is installed:

   ```sh
   rutter --version
   ```

   If it prints a version, rutter is installed. To update it, do the next steps anyway: each install method replaces an older binary. If a cargo command says that rutter is already installed but the shell does not find it, the record of cargo is out of date: add `--force`.

2. Select a way to install, from the tools on the computer:

   | If this command works | Install with                                                               |
   | --------------------- | -------------------------------------------------------------------------- |
   | `cargo binstall -V`   | `cargo binstall rutter`, which downloads a release binary                  |
   | `cargo --version`     | `cargo install rutter --locked`, which builds rutter                       |
   | Neither of them       | A release archive, as [the next section](#install-a-release-archive) shows |

   `cargo install` needs Rust 1.100 or later and takes a few minutes. Both cargo commands put the binary in `~/.cargo/bin`. `cargo binstall` asks for a confirmation, and on its first run it asks whether it can collect statistics. Where nobody can answer a prompt, add `--no-confirm`, and add `--disable-telemetry` if the user does not want the statistics.

3. Install, then make sure that the new binary runs:

   ```sh
   rutter --version
   ```

   If the shell does not find `rutter`, its folder is not on `PATH` yet. Add it for the current shell, then check again:

   ```sh
   export PATH="$HOME/.cargo/bin:$PATH"     # cargo; for an archive: $HOME/.local/bin
   rutter --version
   ```

   This changes only the current shell. To keep it, add the same line to the startup file of your shell. Make sure that the version is the one that you installed: an older copy elsewhere on `PATH` can answer instead.

4. Copy the skill for the agents that you use:

   ```sh
   rutter skill install --global --agent agents --agent claude-code
   ```

   `--agent agents` writes `~/.agents/skills/rutter/`, which pi, Sandpiper, Codex, Cursor, Copilot and other agents read. `--agent claude-code` writes `~/.claude/skills/rutter/` for Claude Code, which reads only its own folder. Leave out the one that you do not need, for example `rutter skill install --global --agent claude-code` if Claude Code is your only agent. Without `--global`, rutter writes the skill into the current project instead.

5. Make sure that the skill is in place. The command prints one line for each folder, with `installed`, `updated` or `unchanged`. Check each folder that it names:

   ```sh
   test -s ~/.agents/skills/rutter/SKILL.md && echo ok
   ```

   A new agent session then finds the skill. To try it, open a project where you used an agent before, and ask "Where did we leave off on this project?"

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

The commands below are for `sh`, `bash` and `zsh`. Run them in one shell, because they share variables.

1. Find the latest version. This prints the address of the latest release, which ends in the tag, such as `v0.10.0`:

   ```sh
   curl -fsSLI -o /dev/null -w '%{url_effective}\n' https://github.com/dljsjr/rutter/releases/latest
   ```

2. Set the version, without its `v`, and your target, then work in a temporary folder:

   ```sh
   version=0.10.0
   target=aarch64-apple-darwin
   cd "$(mktemp -d)"
   ```

3. Download the archive and its checksum file. Use `curl` or the GitHub CLI, not a web browser. On macOS, a browser marks the download as quarantined, and macOS then kills rutter when it starts, because Apple did not notarize it. If that already happened, remove the mark from the binary with `xattr -d com.apple.quarantine ~/.local/bin/rutter`.

   ```sh
   base="https://github.com/dljsjr/rutter/releases/download/v$version"
   curl -fLO "$base/rutter-$version-$target.tar.gz"
   curl -fLO "$base/rutter-$version-$target.tar.gz.sha256"
   ```

4. Make sure that the archive is not damaged. The command must print `OK`:

   ```sh
   shasum -a 256 --check "rutter-$version-$target.tar.gz.sha256"
   ```

5. If `command -v gh` finds the GitHub CLI, also make sure that the release workflow of rutter built the archive. Without the GitHub CLI, skip this step; the checksum of step 4 is still required.

   ```sh
   gh attestation verify "rutter-$version-$target.tar.gz" --repo dljsjr/rutter
   ```

6. Extract the archive, and copy the binary into `~/.local/bin`, which can be missing from `PATH`:

   ```sh
   tar -xzf "rutter-$version-$target.tar.gz"
   mkdir -p ~/.local/bin
   cp "rutter-$version-$target/rutter" ~/.local/bin/
   ```

Then continue with step 3 of [Steps](#steps).

## Notes on cargo-binstall

On Linux, `cargo binstall rutter` installs the glibc build if the system has glibc, and the musl build if it does not. It does not compare the version of glibc. If the glibc is older than 2.35, select the musl build of your processor:

```sh
cargo binstall rutter --targets x86_64-unknown-linux-musl
```

If no archive matches the platform, cargo-binstall builds rutter from source. rutter turns off QuickInstall, the third-party binaries that cargo-binstall can also use.

## Use semantic search

Keyword and regex searches, `tools`, and other commands need no model setup. rutter does not ship the model weights.

By default, the first `search --semantic` downloads [the pinned minishlab/blink-8M revision](https://huggingface.co/minishlab/blink-8M/tree/54c84674b9493639220a4762db2ce261a61daa4d) over HTTPS. rutter downloads only `config.json`, `tokenizer.json`, and `model.safetensors`, about 31.4 MB in total. It prints download status on standard error. It checks each file against the SHA-256 checksum in the binary before it caches the model.

Later searches reuse the verified model offline. If a valid copy is already in the cache, rutter does not download it again. rutter never sends queries or session text over the network.

The cache path ends in `rutter/blink-8M/54c84674b9493639220a4762db2ce261a61daa4d`. The base directory depends on your system:

| System | Cache base directory                                              |
| ------ | ----------------------------------------------------------------- |
| macOS  | `~/Library/Caches`                                                |
| Linux  | `$XDG_CACHE_HOME` if it is an absolute path, otherwise `~/.cache` |

To use a local copy without any network access, put the three files from that revision in one directory. You can copy them from a verified cache on another machine. Set `RUTTER_BLINK_MODEL_DIR` to the directory when you run the search:

```sh
RUTTER_BLINK_MODEL_DIR=/path/to/blink-8M rutter search \
  --semantic 'What retry limit did we settle on for webhooks?' --project .
```

When you set this variable, rutter uses only that directory and checks the same checksums. If a download fails or the files do not pass verification, the semantic search stops with an error. It does not switch to keyword or regex search.

## Update rutter

Install the new version with the method that you used, then copy its skill again:

```sh
rutter skill install --global --agent agents --agent claude-code
```

rutter replaces a copy of the skill that nobody changed and reports `updated`. If you edited your copy, rutter stops and names the folder. To replace your edited copy, add `--force`.

## Remove rutter

1. Remove the binary: `cargo uninstall rutter` for the cargo methods, or delete the file that you copied for an archive.
2. Delete the skill folders, such as `~/.agents/skills/rutter/` and `~/.claude/skills/rutter/`.
3. To remove cached models, delete `rutter/blink-8M` under the [cache base directory](#use-semantic-search).

## Install from a clone

To install the code of the default branch, build rutter from a clone:

```sh
git clone https://github.com/dljsjr/rutter
cd rutter
cargo install --path . --locked
```

The installed copy does not change when the clone changes. After you pull changes, run `cargo install --path . --locked` again, then copy the skill again. [Contributing](docs/contributing.md#try-a-change-in-an-agent-session) shows how to try a change in an agent session.
