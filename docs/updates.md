# JustRite desktop updates

Open **Updates** on Home or use **Settings → Check for updates**. By default, startup checks run at most once a day. Clear the checkbox to use manual checks only. Checking, downloading and installing are separate actions. The editor works offline.

## What the updater checks

The Rust client requests the most recent 30 public releases of [Ahmed-Refaat1/JustRite](https://github.com/Ahmed-Refaat1/JustRite/releases) over HTTPS. It skips drafts, rejects unrecognized tags and compares semantic versions. This preview includes prereleases. Update checks send normal GitHub request information, including the application version. Documents, annotations and project names remain on the computer.

For a newer release, choose **Download and verify update**. The client streams a Windows x64 installer to a temporary file with a size limit of 160 MiB. It checks the executable header and SHA-256 digest. A missing or mismatched digest prevents installation. On **Install update and close JustRite**, the app saves the active draft and rechecks the file before starting the interactive installer. Confirm the destination in setup. An extracted portable folder stays separate.

Verification relies on GitHub's HTTPS release metadata and the security of the repository. This preview does not have a Windows publisher signature. If a release looks unexpected, check the repository and do not run it. If a check fails, the app remains usable and you can retry later.

## Publishing another release

1. Bump the version in both Cargo manifests, the lockfile, Windows resources, setup and documentation. Run `make check` and `make windows`. Verify both packages and the built-in self-test.
2. Publish a release tagged `vMAJOR.MINOR.PATCH` against its source commit. Attach `JustRite-Setup-x64.exe` as a GitHub release asset with a SHA-256 digest, or publish that exact filename at the root of a dedicated `windows-vMAJOR.MINOR.PATCH` branch.
3. For a separate branch, include a plain line in the GitHub release body containing `JustRite-Setup-x64.exe SHA256 ` followed by the 64 hexadecimal digits of the installer digest. The updater builds the download URL from the fixed repository, validated version and filename. It ignores free-form URLs in release descriptions.
4. Run the following opt-in test. It downloads and verifies the latest installer and discards it without running setup.

```sh
cargo test --locked published_installer -- --ignored --nocapture
```

To check the installed client's connection and version detection without downloading anything, run `JustRite.exe --check-updates` and read `%TEMP%\JustRite-update-check.txt`.
