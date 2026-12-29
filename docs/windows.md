# JustRite for Windows

## Getting started

Use 64-bit Windows 10 or 11. The installer and portable build include the Rust engine, client, fonts, drawing editor and the main PDF tools. They require [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), which is already present on most Windows 10 and 11 systems. These development builds are unsigned, so Windows may show an unknown publisher warning.

- **Installer** — Close any running JustRite window, run `JustRite-Setup-x64.exe`, and open JustRite from Start. It installs under `%LOCALAPPDATA%\Programs\JustRite`, adds Start and desktop shortcuts and registers JustRite for **Open with**. Existing default apps stay unchanged.
- **Portable ZIP** — Extract the entire `JustRite-Portable-x64.zip` and run `JustRite\JustRite.exe`. Keep the adjacent tools, web assets, and loader DLL together. Only the program is portable. Your workspace lives in your Windows user profile.

You can drag files onto Home, use Ctrl + O to open PDFs and boards, Ctrl + N for a board, or Ctrl + K to search from Home. Explorer launches forward the selected file to the first instance. Opening a file imports a copy. **Save** in the PDF editor updates that working copy. Use **Save as** to write elsewhere. Boards save automatically. Choose **Save a copy** for a .justrite file including comments and votes or **Export** for a drawing in Excalidraw, SVG, PNG or PDF format. Check the output before replacing an original.

## Local data and privacy

The two packages share `%LOCALAPPDATA%\JustRite`. Close the app before backing up or restoring the `Workspace` subfolder. The separate `WebView2` directory holds the window profile and local preferences. Uninstalling through Windows Settings leaves your data in place. Removing the portable program folder also leaves your data in place.

A single process owns the workspace, opens a native window through Tao and Wry, and binds the Rust backend to IPv4 loopback on port 43829 or a dynamically assigned port if occupied. The initial navigation uses a fresh random session key. Subsequent calls use a session cookie. A second launch uses the profile's local inbox to open the selected document. No external server, account, Docker, Java, Rust or Node.js setup is required to use the desktop app.

This edition is for local work. Use the [self-hosted edition](../README.md#run-locally) for live multi-user boards. The desktop app and server maintain separate data directories. Transfer documents using the export and import controls. Local files are unencrypted. Open trusted documents only.

## PDF tools

| Included or optional | Functions |
| --- | --- |
| Included qpdf | Page selection, reordering, splitting, combining, passwords, validation, compression and repair |
| Included Poppler programs | Rendering, thumbnails for transformations, font reports, image extraction, HTML and text |
| Included Tesseract | English OCR and orientation data. Additional recognition languages require the matching trained data files in `tools\tesseract\tessdata`. |
| [Ghostscript](https://ghostscript.com/releases/gsdnld.html) | Optional for grayscale, PDF/A settings and an alternate compression and repair engine. Validate archival output independently. |
| [LibreOffice](https://www.libreoffice.org/download/download-libreoffice/) | Optional for Office to PDF, PDF to Word and Markdown to PDF |
| [Pandoc](https://pandoc.org/installing.html) | Optional for Markdown conversion and image-based PowerPoint export |
| Poppler with pdfsig.exe on PATH | Optional signature inspection. Certificate signing with a PKCS #12 identity is built into JustRite. |

Restart JustRite after installing optional tools. The app looks in its bundled tool folders, common installation folders and absolute PATH entries. See [feature coverage](coverage.md) for editing limits.

## Build an installer on Linux

Use Python 3.11+, a current stable Rust and Cargo toolchain, Node.js 22 or 24, curl, Perl, Make, an x64 MinGW-w64 cross toolchain with windres, 7-Zip with NSIS extraction and NSIS 3.11 with amd64-unicode support. On Debian 13 the Windows packaging tools are available as `gcc-mingw-w64-x86-64-posix`, `binutils-mingw-w64-x86-64`, `7zip`, `nsis` and `nsis-common`. Run from the repository root.

```sh
rustup target add x86_64-pc-windows-gnu
make windows
```

The build compiles the static web client and Windows executable with vendored OpenSSL. The package script verifies checksums for each separately downloaded runtime or license. It collects notices, selects helper programs and their DLL dependencies, and creates both files under `target/windows/`. Set `SEVENZIP` to a custom 7z executable or `JUSTRITE_BUNDLES` to a cache of the pinned downloads. The source archive excludes dependency caches and built binaries.

## Verify a build

Run the following in PowerShell from the installed or extracted folder. The self-test works in an isolated temporary workspace, creates PDF and board samples, checks access control and imports, and processes PDF files with the bundled programs.

```powershell
$run = Start-Process .\JustRite.exe -ArgumentList '--self-test' -Wait -PassThru
$run.ExitCode
Get-Content "$env:TEMP\JustRite-diagnostics.txt"
```

An exit code of zero means the diagnostics passed. The self-test does not open the interface. On Windows also check the window, Ctrl + O, Save As, the unsaved-edits prompt, opening files from Explorer, and reopening a saved board after restarting.
