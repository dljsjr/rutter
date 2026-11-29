# Install rutter

This page shows you how to install rutter for an agent harness or for your own shell. A harness is the agent program that writes the session files, such as pi or Claude Code. The page also shows you how to keep rutter current and how to correct a build problem.

Each installation builds rutter from source. Before you start, install a Rust toolchain, for example from [rustup](https://rustup.rs).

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
