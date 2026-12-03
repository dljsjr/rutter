# Install rutter

This page shows you how to install rutter for an agent harness or for your own shell. A harness is the agent program that writes the session files, such as pi or Claude Code. The page also shows you how to keep rutter current and how to correct a build problem.

The pi package and the Claude Code plugin build rutter from source. Before you install them, install a Rust toolchain, for example from [rustup](https://rustup.rs). For your own shell, you can also install a prebuilt binary.

## Install for pi

```sh
pi install git:github.com/dljsjr/rutter
```

pi clones the repository and runs its `postinstall` script, `scripts/setup.sh`. This script builds `target/release/rutter` in the clone.

The package adds two things to pi. The first is the `rutter` skill, a set of instructions for the agent. It tells the agent which commands answer common questions about past sessions. The second is an extension. It appends the `bin/` directory of the package to `PATH` for the commands of the agent. It also runs `scripts/setup.sh` in the background at the start of each session.

To update the package, run:

```sh
pi update git:github.com/dljsjr/rutter
```

`pi update --extensions` updates all installed packages. An update builds rutter again. To remove the package, run `pi remove git:github.com/dljsjr/rutter`.

## Install for Claude Code

```sh
claude plugin marketplace add dljsjr/rutter
claude plugin install rutter@rutter
```

The repository is its own marketplace, that is, a catalog of plugins for Claude Code. The plugin is at the root of the repository. Claude Code runs no installation scripts. Thus the plugin builds rutter with a `SessionStart` hook, a command that Claude Code runs when a session starts. In the first session after an installation or an update, the hook runs `scripts/setup.sh` in the background. If the build fails, Claude Code tells the agent. Until the build finishes, `rutter` says that it is not built yet.

To update the plugin, run `claude plugin update rutter@rutter`. Claude Code does not update plugins from this marketplace automatically. To get automatic updates, turn on auto-update for the marketplace in the Marketplaces tab of `/plugin`. To remove the plugin, run `claude plugin uninstall rutter@rutter`.

## Install for Codex

Codex has no package for rutter. Install the `rutter` command for your shell as the next section shows, then install the skill where Codex reads skills:

```sh
rutter skill install --global
```

In a Codex session, rutter reads the sessions of Codex by default, because Codex sets `CODEX_THREAD_ID` for its commands. [Session stores](harnesses.md#codex-sessions) describes how rutter reads them.

## Install for your own shell

Use one of these methods. Each one installs the `rutter` command for your shell.

### Install a release archive

Each [release](https://github.com/dljsjr/rutter/releases) has an archive for each platform. For Linux, it has two archives for each processor, a glibc build and a musl build:

| Platform                             | Archive                                              |
| ------------------------------------ | ---------------------------------------------------- |
| Linux on 64-bit Intel and AMD, glibc | `rutter-<VERSION>-x86_64-unknown-linux-gnu.tar.gz`   |
| Linux on 64-bit Intel and AMD, musl  | `rutter-<VERSION>-x86_64-unknown-linux-musl.tar.gz`  |
| Linux on 32-bit Intel and AMD, glibc | `rutter-<VERSION>-i686-unknown-linux-gnu.tar.gz`     |
| Linux on 32-bit Intel and AMD, musl  | `rutter-<VERSION>-i686-unknown-linux-musl.tar.gz`    |
| Linux on 64-bit ARM, glibc           | `rutter-<VERSION>-aarch64-unknown-linux-gnu.tar.gz`  |
| Linux on 64-bit ARM, musl            | `rutter-<VERSION>-aarch64-unknown-linux-musl.tar.gz` |
| macOS on Intel                       | `rutter-<VERSION>-x86_64-apple-darwin.tar.gz`        |
| macOS on Apple silicon               | `rutter-<VERSION>-aarch64-apple-darwin.tar.gz`       |

The two Linux builds hold the same rutter. They use a different C library, the system library that a program uses to read files and to get memory. Select the build for your system:

- The glibc build is for most distributions. It needs glibc 2.35 or later. Ubuntu 22.04, Debian 12, Fedora 36 and their later versions have it. To see the version of glibc on your system, run `ldd --version`.
- The musl build is static. A static binary holds its C library, so it operates on each Linux distribution. Use it on Alpine Linux and on systems with a glibc older than 2.35. At this time, the musl build is slower. A command takes up to three times as long as with the glibc build.

Each archive holds the `rutter` binary, the skill in `skills/rutter/`, the README and the licenses. In the commands below, replace `<VERSION>` with the version, such as `0.9.0`, and `<TARGET>` with the target of your archive, such as `aarch64-apple-darwin`.

1. Download the archive for your platform and its `.sha256` file. To download them from the latest release with the GitHub CLI, run:

   ```sh
   gh release download --repo dljsjr/rutter --pattern 'rutter-*-<TARGET>.tar.gz*'
   ```

   You can also download them from the release page. On macOS, use `gh` or `curl`, not a web browser. If a web browser downloads the archive, macOS can stop rutter from starting, because Apple did not sign the binary.

2. Make sure that the archive is not damaged:

   ```sh
   shasum -a 256 --check rutter-<VERSION>-<TARGET>.tar.gz.sha256
   ```

3. If you have the GitHub CLI, make sure that the release workflow of rutter built the archive:

   ```sh
   gh attestation verify rutter-<VERSION>-<TARGET>.tar.gz --repo dljsjr/rutter
   ```

4. Extract the archive, and copy the binary into a directory on your `PATH`, for example `~/.local/bin`:

   ```sh
   tar -xzf rutter-<VERSION>-<TARGET>.tar.gz
   cp rutter-<VERSION>-<TARGET>/rutter ~/.local/bin/
   ```

To update rutter, install the archive of the new release in the same way. To remove rutter, delete the binary.

### Install with cargo-binstall

[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) downloads the release archive for your platform and installs the binary into `~/.cargo/bin`:

```sh
cargo binstall rutter
```

On Linux, cargo-binstall installs the glibc build if your system has glibc, and the musl build if it does not. It does not compare the version of glibc. If your glibc is older than 2.35, select the musl build with `--targets`:

```sh
cargo binstall rutter --targets x86_64-unknown-linux-musl
```

For another processor, use the target name of its musl archive from the table in [Install a release archive](#install-a-release-archive), such as `aarch64-unknown-linux-musl`.

If no archive matches your platform, cargo-binstall builds rutter from source. rutter turns off QuickInstall, the third-party binaries that cargo-binstall can also use. To update rutter, run the same command again. To remove rutter, run `cargo uninstall rutter`.

### Install from crates.io

To build rutter from source, you need Rust 1.100 or later. cargo builds rutter and installs it into `~/.cargo/bin`:

```sh
cargo install rutter --locked
```

`--locked` builds with the dependency versions that the release was tested with. To update rutter, run the same command again. To remove rutter, run `cargo uninstall rutter`.

### Install from a clone

To install the code of the default branch, build rutter from a clone:

```sh
git clone https://github.com/dljsjr/rutter
cd rutter
cargo install --path . --locked
```

The installed copy does not change when the clone changes. After you pull changes, run `cargo install --path . --locked` again.

## Install the skill for your agents

The pi package and the Claude Code plugin install the skill for you. If you installed rutter yourself, for example with `cargo install`, rutter can install the skill. The binary holds a copy of the skill that matches it.

In your project, run:

```sh
rutter skill install
```

The command writes the skill into the root of the repository that holds the current directory. Outside a repository, it writes into the current directory. It selects the folder for the agent that runs it:

- `.claude/skills/rutter/` for Claude Code.
- `.agents/skills/rutter/` for all other agents, such as pi, Codex and Cursor. This is the shared folder of the Agent Skills convention.

In your own shell, rutter cannot know your agent, so it uses `.agents/skills/rutter/`. To select the folders yourself, give `--agent` one or more times:

```sh
rutter skill install --agent agents --agent claude-code
```

To install the skill for all your projects, add `--global`. The skill then goes into your home directory, for example `~/.claude/skills/rutter/`.

After you update rutter, run the same command again with `--force`. If the skill changed, rutter stops without `--force`, because the folder holds the files of the older skill. With `--force`, rutter replaces the folder, so that the skill matches the new binary. The [command reference](commands.md#skill) gives each option.

## Make sure that the right rutter runs

The two harnesses put the `bin/` directory of the package after the directories that are already on `PATH`. If you also installed rutter yourself, for example with `cargo install`, your copy runs first. Keep your copy current or remove it, so that it accepts each option that the skill shows. To see which copy runs, use:

```sh
command -v rutter
```

## Fix a failed build

At the start of each session, `scripts/setup.sh` builds rutter again if `Cargo.toml`, `Cargo.lock` or a file in `src/` or `skills/rutter/` is newer than the binary. The binary holds a copy of the skill, so a change to the skill also starts a build. If no file is newer, it does nothing. If it cannot build, it prints one of these messages:

| Message                                      | Cause and fix                                                                                                       |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `rutter cannot build: cargo is not on PATH.` | `setup.sh` did not find a Rust toolchain. Install one, then start a new session                                     |
| `rutter cannot build: cargo build failed`    | The build failed. Run `sh <PACKAGE>/scripts/setup.sh` to see the output of `cargo`                                  |
| `rutter is not built yet in <PACKAGE>.`      | The build is not finished, or it failed. Wait a few minutes. If the message stays, run the `setup.sh` that it names |

`<PACKAGE>` is the directory of the clone of the package. Each message gives the full path.
