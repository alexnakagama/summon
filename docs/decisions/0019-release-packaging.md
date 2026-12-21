# ADR 0019: Release packaging

Status: Accepted
Date: 2026-12-20

## Context
Installing summon meant building from source (`cargo install --path .`), which needs a C++ toolchain
for whisper.cpp. Releases should let others install it on Fedora without building.

## Decisions
- GitHub Actions. `ci.yml` runs Verify (fmt, clippy, test) on pushes to master and on pull requests.
  `release.yml` runs on a `v*` tag: it checks the tag equals `v` + the `Cargo.toml` version, tests,
  builds, and attaches an RPM and `SHA256SUMS` to a GitHub Release.
- Both jobs run in a `fedora:45` container on `ubuntu-latest`, not on Ubuntu itself: the binary links
  against glibc, libstdc++ and ALSA, so it is built where it will run. Bump the image with Fedora.
- RPM via `cargo generate-rpm` (metadata in `Cargo.toml`), not a spec file: no rpmbuild setup, one
  place for the version. It installs `/usr/bin/summon`, the user unit in
  `/usr/lib/systemd/user/summon.service` and the license. Library requirements are found from the
  binary; `alsa-lib` is also listed by name.
- Two unit files: `packaging/summon.service` (`%h/.cargo/bin/summon`, for `cargo install`) and
  `packaging/rpm/summon.service` (`/usr/bin/summon`). systemd needs an absolute path and does not
  search `~/.cargo/bin`.
- The speech model is not in the RPM (too big, and summon never downloads anything). Users fetch it
  once as in `docs/setup.md`.
- License: MIT.
- The RPM is not signed and there is no dnf repository; `SHA256SUMS` is the only integrity check.

## Checked
The release steps ran in a local `fedora:45` container: the RPM built, installed with `dnf`, and
`summon --help` ran. The workflows themselves have not run on GitHub yet.

## Limits
- x86_64 only. The RPM needs the Fedora version it was built on, or newer.
- The RPM does not depend on `kstart`, `wpctl` or KWin; they come with KDE Plasma on Fedora.
- No updates through `dnf upgrade` (a COPR repository would give that).
