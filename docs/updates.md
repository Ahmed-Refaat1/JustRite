# JustRite desktop updates

Open **Updates** on Home or use **Settings → Check for updates**. By default, startup checks run at most once a day. Clear the checkbox for manual checks only. Checking, downloading and installing are separate actions. The editor works offline.

## How updates work

The Rust client requests the 30 most recent public [GitHub releases](https://github.com/Ahmed-Refaat1/JustRite/releases) over HTTPS. It skips drafts, other platforms and unrecognized tags, and compares semantic versions. Preview releases are included. The request identifies the app version. Documents, annotations and project names remain on the computer.

For a newer release, choose **Download and verify update**. JustRite streams the matching package to a temporary file with a 160 MiB limit. It checks the file header and SHA-256 digest. A missing or mismatched digest blocks the update.

- On Windows choose **Install update and close JustRite**. The app saves the active draft and rechecks the file before starting the interactive installer. Confirm the destination in setup. An extracted portable folder stays separate.
- On Linux and macOS choose **Save verified update**. Choose a destination, quit the old app and extract the replacement. The app verifies the saved data again before replacing the selected file. The old app and user projects remain in place.

Verification relies on GitHub's HTTPS release metadata and the security of the repository. Windows builds are unsigned. The Mac app uses an ad hoc signature. Check the repository if a release looks unexpected. If a check fails, the app remains usable and you can retry later.

## Publishing another release

1. Bump both Cargo manifests, the lockfile, Windows resources, setup and documentation. Run `make check` and build the [Windows packages](windows.md) and [portable archives](portable.md).
2. Publish a release tagged `vMAJOR.MINOR.PATCH` against the source commit. Attach each package as a GitHub release asset with its SHA-256 digest, or publish it at the root of the matching branch below.
3. For branch downloads add a separate line for each package in the release body. Use the filename, one space, `SHA256`, another space and the 64 hexadecimal digits. The client constructs URLs from the fixed repository, validated version and platform filename. It ignores URLs in release descriptions.
4. Verify public download links and run the opt-in test on the target platform. It downloads and verifies the package, then discards it without launching it.

| Platform | Package | Branch |
| --- | --- | --- |
| Windows x64 | `JustRite-Setup-x64.exe` | `windows-vMAJOR.MINOR.PATCH` |
| Linux x86-64 | `JustRite-Linux-x86_64.tar.gz` | `portable-vMAJOR.MINOR.PATCH` |
| macOS Universal | `JustRite-macOS-universal.zip` | `portable-vMAJOR.MINOR.PATCH` |

```sh
cargo test --locked published_installer -- --ignored --nocapture
```

Pass `--check-updates` to the executable to check its connection and version detection without downloading the package. On Windows read `%TEMP%\JustRite-update-check.txt`. On Linux and Mac read the output in the terminal.
