# Install rutter

This page shows you how to install rutter for an agent harness or for your own shell. A harness is the agent program that writes the session files, such as pi or Claude Code. The page also shows you how to keep rutter current and how to correct a build problem.

Each installation builds rutter from source. Before you start, install a Rust toolchain, for example from [rustup](https://rustup.rs). Also install the `duckdb` command, version 2.0 or later, and make sure that it is on `PATH`.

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

## Install for your own shell

Build rutter from a clone and install it into `~/.cargo/bin`:

```sh
git clone https://github.com/dljsjr/rutter
cd rutter
cargo install --path . --locked
```

The installed copy does not change when the clone changes. After you pull changes, run `cargo install --path . --locked` again.

## Make sure that the right rutter runs

The two harnesses put the `bin/` directory of the package after the directories that are already on `PATH`. If you also installed rutter yourself, for example with `cargo install`, your copy runs first. Keep your copy current or remove it, so that it accepts each option that the skill shows. To see which copy runs, use:

```sh
command -v rutter
```

## Fix a failed build

At the start of each session, `scripts/setup.sh` builds rutter again if a file in `src/`, `Cargo.toml` or `Cargo.lock` is newer than the binary. If no file is newer, it does nothing. If it cannot build, it prints one of these messages:

| Message                                      | Cause and fix                                                                                                       |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `rutter cannot build: cargo is not on PATH.` | `setup.sh` did not find a Rust toolchain. Install one, then start a new session                                     |
| `rutter cannot build: cargo build failed`    | The build failed. Run `sh <PACKAGE>/scripts/setup.sh` to see the output of `cargo`                                  |
| `rutter is not built yet in <PACKAGE>.`      | The build is not finished, or it failed. Wait a few minutes. If the message stays, run the `setup.sh` that it names |
| `rutter needs the duckdb command`            | `duckdb` is not on `PATH`. Install DuckDB 2.0 or later                                                              |

`<PACKAGE>` is the directory of the clone of the package. Each message gives the full path.
