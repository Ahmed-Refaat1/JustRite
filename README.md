JustRite 0.5.0 brings the Rust desktop editor to Linux and macOS and adds automatic arrow connections on all three platforms.

## Downloads

| System | Package |
| --- | --- |
| Linux x86-64, glibc 2.35 or newer | [Linux portable archive](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-Linux-x86_64.tar.gz) |
| macOS, Apple silicon and Intel | [Universal Mac app](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-macOS-universal.zip) |
| Windows 10 or 11 x64 | [Installer](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.5.0/JustRite-Setup-x64.exe) · [Portable ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.5.0/JustRite-Portable-x64.zip) |

[Source ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-Source.zip) · [SHA-256 checksums](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-SHA256.txt) · [Portable guide](https://github.com/Ahmed-Refaat1/JustRite/blob/v0.5.0/docs/portable.md) · [Windows guide](https://github.com/Ahmed-Refaat1/JustRite/blob/v0.5.0/docs/windows.md)

## Insert a symbol into a diagram

Open the [sample board](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/Request-routing.justrite) and drag **Cache** over the arrow between Client and API server. Release when **Insert on connector** appears. Move the new symbol to see both arrows follow. You can also drop an existing shape on an arrow, attach a loose endpoint, or hold Alt (Option on Mac) to skip connecting. Undo reverses the entire drop in one step.

![JustRite on Linux showing a highlighted connector during a drop](https://raw.githubusercontent.com/Ahmed-Refaat1/JustRite/v0.5.0/docs/insert-linux.png)

## Getting started

- **Linux** — Extract the archive and run JustRite inside the folder. Keep the lib directory next to the executable. A desktop with OpenGL and X11 or Wayland is required.
- **Mac** — Extract the ZIP, move JustRite.app to Applications or another folder and open it. The app has an ad hoc signature and is not notarized by Apple. macOS may ask you to approve the app.
- **Windows** — Run setup, extract the portable ZIP, or use Home → Updates from version 0.4.0. The Windows build is unsigned.
- **All platforms** — Use Save as to transfer editable JustRite projects. Local drafts stay in your user profile. Home → Updates checks the matching platform package and verifies its SHA-256 digest. On Linux and Mac save the archive and extract it after closing the old app.

The Linux and Mac apps include a Rust PDF renderer for viewing, annotations, text editing and presentations. Additional PDF tools and OCR can use separately installed qpdf, Poppler and Tesseract. The Windows package includes these helpers. The preview has limitations with complex PowerPoint layouts, multimedia and some PDF text encodings.

## Verification

The [native desktop builds](https://github.com/Ahmed-Refaat1/JustRite/actions/runs/52690103153) passed 22 automated tests on Ubuntu 22.04 and macOS 15. Both extracted apps opened a window and rendered a PowerPoint slide. The Mac launch test ran on Apple silicon. The Intel slice was verified in the archive. Windows checks ran under Wine on Linux.

### Package hashes

```text
JustRite-Setup-x64.exe SHA256 c266bfb9692bca724e8efc4651486e26eb06153d745a133bdccf8e49c7db9164
JustRite-Linux-x86_64.tar.gz SHA256 7f22b05848b473e79d84191c4ecbc526ef69e101d87d7da9db2e23ad9405a26a
JustRite-macOS-universal.zip SHA256 820e5592ff7a95d82ea9a6192eeab19108ef47d7eb4cd347c9cfdafe0440f0be
```

Built from [7590d0ee2321b9438b9d71f65f155187a8e54269](https://github.com/Ahmed-Refaat1/JustRite/commit/7590d0ee2321b9438b9d71f65f155187a8e54269).
