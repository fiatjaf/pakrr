# Release Guide

This document describes the release process for the pakrr
repository. All packages follow [Semantic Versioning][semver].

[semver]: https://semver.org/

## Packages

| Package         | Location                       | Registry  |
| --------------- | ------------------------------ | --------- |
| `pakrr`         | `pakrr/Cargo.toml`             | crates.io |
| `pakrr-gateway` | `gateway/Cargo.toml`           | crates.io |
| `pakrr` (npm)   | `bindings/js/pkg/package.json` | npm       |

`pakrr` is the primary crate. A single GitHub release publishes all three
packages. The npm package uses the same version as `pakrr`, while
`pakrr-gateway` is versioned independently. A major gateway release can ship
alongside a patch release of `pakrr`.

## Semantic Versioning

Every version bump must follow semver strictly:

- **Major** -- breaking API changes.
- **Minor** -- new functionality, backwards-compatible.
- **Patch** -- bug fixes, no API changes.

Pre-release versions (e.g. `5.1.0-rc.1`, `0.1.4-rc.3`) are
allowed for early testing on npm or crates.io.

## Files to Update

1. **`pakrr/Cargo.toml`** -- bump `version`. The GitHub tag must match this
   version.
2. **`gateway/Cargo.toml`** -- bump its independent `version` and update its
   `pakrr` dependency requirement to the new `pakrr` version.
3. **`bindings/js/pkg/package.json`** -- set `version` to the new `pakrr`
   version.

### Lock file

4. **`Cargo.lock`** -- run `cargo check` (or `cargo build`) after
   editing any `Cargo.toml` so the lock file reflects the new
   versions. Commit the updated lock file in the same PR.

## Release Process

### 1. Dry run

After bumping versions, verify that everything compiles and
packages correctly **before** opening the PR.

```sh
# Rust crates
cargo publish -p pakrr --dry-run
cargo publish -p pakrr-gateway --dry-run

# JS bindings
cd bindings/js/pkg && npm run build
```

Fix any errors before proceeding.

### 2. Open a version-bump PR

Create a branch (e.g. `chore/v5.1.0`) and commit the version
changes listed above. The PR title should follow the pattern:

```
chore: release v5.1.0
```

Include a summary of what changed since the last release in the
PR description.

### 3. Review and merge

Get the PR reviewed and merge it into `main`.

### 4. Create a GitHub release (and tag)

Create the release on the GitHub website -- this also creates the git tag in
one step. The tag matches the `pakrr` and npm versions. For example, `v8.0.2`
can publish `pakrr` 8.0.2 to crates.io, `pakrr-gateway` 3.0.0, and the npm
package `pakrr` 8.0.2.

1. Go to **Releases > Draft a new release**.
2. Click **Choose a tag**, type `v8.0.2`, and select
   **Create new tag: v8.0.2 on publish**.
3. Set the target branch to `main`.
4. Set the release title to the tag name.
5. Click **Publish release**. The release workflow generates the changelog
   from Git history and adds it to the release description.

There is no changelog file; the GitHub release is the canonical
record of what changed. Publishing a `v*` tag triggers the release workflow,
which validates the tag, publishes all three packages, and attaches gateway
binary archives for Linux amd64/arm64, Windows amd64, and macOS amd64/arm64
to the GitHub release. The release notes list each package version.

### 5. Publish packages

The release workflow publishes `pakrr` before `pakrr-gateway` so the gateway's
dependency is available on crates.io. It also builds and publishes the npm
package with provenance. Stable npm versions use the `latest` dist-tag;
prereleases use `next`. The gateway Docker image uses the GitHub release tag; the
release notes identify the gateway crate version.

Before the first automated release, configure trusted publishing for the `pakrr`
and `pakrr-gateway` crates on crates.io and for the `pakrr` package on npm. Each
publisher must trust `.github/workflows/release.yml` in this repository.

npm trusted publishing requires the package to already exist, so claim the
`pakrr` name with one manual `npm publish` from `bindings/js/pkg` (or a granular
automation token) before switching the workflow over to OIDC publishing. The
name is currently unclaimed on the public registry.

Release binaries are built natively, without `cross` or Docker: Linux amd64
and arm64 on Ubuntu with musl, Windows amd64 on Windows with MinGW, and macOS
arm64/amd64 on macOS. To build locally, install the target with
`rustup target add <target>` and run
`.scripts/build-gateway-artifacts.sh <target> <platform>` on a compatible host.
For example:

```sh
rustup target add x86_64-unknown-linux-musl
.scripts/build-gateway-artifacts.sh x86_64-unknown-linux-musl linux-amd64
```

Linux musl builds need `musl-tools` (or a native musl toolchain); Windows
GNU builds need MinGW.

## Checklist

```
[ ] Version bumped in pakrr/Cargo.toml
[ ] Version bumped in gateway/Cargo.toml
[ ] Gateway's pakrr dependency requirement updated to the new pakrr version
[ ] bindings/js/pkg/package.json version matches pakrr
[ ] Cargo.lock updated (cargo check)
[ ] Dry run passed (cargo publish --dry-run, npm build)
[ ] PR opened, reviewed, and merged
[ ] GitHub release created (tag + release notes)
[ ] Release workflow published both crates to crates.io
[ ] Release workflow published the npm package
[ ] Gateway binary archives attached to the GitHub release
[ ] Gateway Docker image published with the GitHub release tag
```
