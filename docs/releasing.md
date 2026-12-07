# Release rutter

A release starts when you push a version tag, such as `v0.9.0`. The release workflow, `.github/workflows/release.yml`, then does these steps:

1. It makes sure that the tag matches the version in `Cargo.toml`.
2. It builds rutter with `cargo auditable` on each release target, and tests it on each target except Apple silicon, which it cross-compiles. `cargo auditable` records the dependencies in the binary.
3. It packs an archive and a SHA-256 checksum file for each target.
4. It attests the archives. An attestation is a signed record of the workflow run that built a file.
5. It creates the GitHub release, with the changelog of the version as its notes.
6. After you approve it, it publishes the crate on crates.io.

## When to release

- A minor release, such as 0.9.0, holds everything that a sprint changes. This includes the skill and the revisions after its field tests.
- A patch release, such as 0.9.1, is only for a fix to something that is already released.
- A change to the documentation alone needs no release. A change to the skill reaches users with the next release, because users install the skill from their binary with `rutter skill install`.

## Release archives

Each release has eight archives. Seven are built and tested on a GitHub runner of their own platform. The Apple silicon archive is cross-compiled on an Intel macOS runner, because GitHub's hosted Apple silicon runners have often had no capacity for a release. That job cannot run arm64 code, so it checks that the binary is for arm64 and has a valid signature instead of running the tests. The nightly workflow still tests Apple silicon natively, in a separate job that nothing waits for.

| Target                       | Platform                             | Runner             |
| ---------------------------- | ------------------------------------ | ------------------ |
| `x86_64-unknown-linux-gnu`   | Linux on 64-bit Intel and AMD, glibc | `ubuntu-22.04`     |
| `x86_64-unknown-linux-musl`  | Linux on 64-bit Intel and AMD, musl  | `ubuntu-24.04`     |
| `i686-unknown-linux-gnu`     | Linux on 32-bit Intel and AMD, glibc | `ubuntu-22.04`     |
| `i686-unknown-linux-musl`    | Linux on 32-bit Intel and AMD, musl  | `ubuntu-24.04`     |
| `aarch64-unknown-linux-gnu`  | Linux on 64-bit ARM, glibc           | `ubuntu-22.04-arm` |
| `aarch64-unknown-linux-musl` | Linux on 64-bit ARM, musl            | `ubuntu-24.04-arm` |
| `x86_64-apple-darwin`        | macOS on Intel                       | `macos-15-intel`   |
| `aarch64-apple-darwin`       | macOS on Apple silicon               | `macos-15-intel`   |

For each Linux processor, a release has two builds:

- The glibc build uses the glibc C library of the system. A glibc binary operates only with the glibc version that it was built with, or with a newer one. So the workflow builds it on `ubuntu-22.04`, the oldest Ubuntu runner, and the binary needs glibc 2.35 or later. After the build, the workflow reads the glibc versions that the binary needs. If one is newer than 2.35, the build fails. This is the archive for most Linux users.
- The musl build is static. It holds the musl C library, so it operates on Alpine Linux and systems with an older glibc. The musl jobs use a pinned Zig compiler to build the TLS library for each target. The memory allocator of musl is slow when many threads get memory at the same time, and rutter reads files on many threads. At this time, the musl build takes two and a half to three times as long as the glibc build for the same command.

On Linux, `cargo binstall rutter` installs the glibc build if the system has glibc, and the musl build if it does not. [Install rutter](../INSTALL.md#install-a-release-archive) tells users which archive to select.

When GitHub retires the `ubuntu-22.04` runners, move the glibc targets to the oldest Ubuntu runners that remain, in `nightly.yml` and `release.yml`. Then change `NEWEST_GLIBC` in `release.yml`, and the glibc version on this page, in [Install rutter](../INSTALL.md) and in the README.

The archive `rutter-<VERSION>-<TARGET>.tar.gz` holds one folder, `rutter-<VERSION>-<TARGET>/`, with these files:

- `rutter`, the binary.
- `skills/rutter/`, the skill that matches the binary.
- `README.md`.
- `LICENSE` and `LICENSE-DOCS`.

Next to each archive is `rutter-<VERSION>-<TARGET>.tar.gz.sha256`, its SHA-256 checksum. `cargo binstall rutter` finds the archives through `[package.metadata.binstall]` in `Cargo.toml`.

## Make a release

You need jj, [git-cliff](https://git-cliff.org), and the GitHub CLI, `gh`, signed in to an account that can approve the `release` environment.

1. Start a new change on `main`:

   ```sh
   jj new main
   ```

2. In `Cargo.toml`, set `version` to the new version.

3. Run the checks in [Contributing](contributing.md#run-the-checks). They must pass. The build also writes the new version into `Cargo.lock`.

4. Make the changelog again, with the new version:

   ```sh
   git cliff --tag vX.Y.Z --output CHANGELOG.md
   ```

   The commits since the last tag go into a section for `X.Y.Z`. Read the section. If a commit is in the wrong section, see [Write the commit message](contributing.md#write-the-commit-message).

5. Commit the change. The summary must start with `Release` or `Close sprint`, so that the changelog leaves the commit out:

   ```sh
   jj commit -m "Release X.Y.Z"
   ```

6. Move `main` and the tag to the release commit:

   ```sh
   jj bookmark set main -r @-
   jj tag set vX.Y.Z -r @-
   ```

7. Push `main`, then the tag:

   ```sh
   jj git push --bookmark main
   jj git push --tag vX.Y.Z
   ```

   The tag starts the release workflow. To follow it, run `gh run watch`.

8. When the job "Publish to crates.io" waits, approve it. On the page of the workflow run, select "Review deployments", select `release`, and approve.

## Make sure that the release is correct

1. Look at the release:

   ```sh
   gh release view vX.Y.Z --repo dljsjr/rutter
   ```

   It must show the eight archives and their eight `.sha256` files.

2. Download one archive and its checksum file, and check them:

   ```sh
   gh release download vX.Y.Z --repo dljsjr/rutter --pattern 'rutter-X.Y.Z-aarch64-apple-darwin.tar.gz*'
   shasum -a 256 --check rutter-X.Y.Z-aarch64-apple-darwin.tar.gz.sha256
   gh attestation verify rutter-X.Y.Z-aarch64-apple-darwin.tar.gz --repo dljsjr/rutter
   ```

   `gh attestation verify` makes sure that the release workflow of `dljsjr/rutter` built the archive.

3. Make sure that crates.io shows the new version at <https://crates.io/crates/rutter>.

## If a release fails

- If a job failed for a reason outside the code, such as a runner problem, run the failed jobs again: `gh run rerun <RUN_ID> --failed`.
- If the tag check, a build or a test failed, nothing is published. Do not move the tag. Fix the problem in a new commit, and release the next patch version.
- If only the publication on crates.io failed, fix the cause, such as the trusted publisher on crates.io. Then run the failed job again.

## Set up the repository once

Do these steps once, before the first release:

1. In the settings of the repository, create the environment `release`. Add yourself as a required reviewer. Under the deployment rules, allow only tags that match `v*`.
2. Turn on the Actions policy that requires the workflow lockfile, `.github/workflows/actions.lock`.
3. Add a ruleset that stops changes to and deletions of the tags that match `v*`.
4. Turn on immutable releases. GitHub then does not let anyone change the files of a published release.

## Publish on crates.io for the first time

crates.io trusted publishing lets the workflow publish without a stored token. crates.io gives the workflow a token that is valid for a short time. Trusted publishing operates only for a crate that already exists. So you publish the first version yourself, with a token:

1. Push the tag of the first version, as in [Make a release](#make-a-release). When the job "Publish to crates.io" waits for approval, reject it. The GitHub release stays.
2. On crates.io, create an API token with the scope `publish-new` and a short expiry date.
3. Publish from a clean working copy at the tag:

   ```sh
   jj new vX.Y.Z
   cargo login
   cargo publish --locked
   cargo logout
   ```

   `cargo login` reads the token from standard input.

4. On crates.io, revoke the token.
5. In the settings of the crate on crates.io, add a trusted publisher for GitHub with these values:

   | Field             | Value         |
   | ----------------- | ------------- |
   | Repository owner  | `dljsjr`      |
   | Repository name   | `rutter`      |
   | Workflow filename | `release.yml` |
   | Environment       | `release`     |

6. Under the trusted publisher, select "Require trusted publishing for all new versions". crates.io then refuses a version that is published with an API token.

From the next release, the workflow publishes the crate through trusted publishing. To publish a version yourself again, you must first clear the setting of step 6.
