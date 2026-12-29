# JustRite

JustRite is a native Rust desktop app for drawing diagrams, annotating PDFs and marking up PowerPoint slides on Windows 10 and 11 x64. Open a file, draw on it and save a separate copy. Your local draft keeps strokes and shapes editable.

**[Download the Windows installer](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.2.0/JustRite-Setup-x64.exe)** · [Portable ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.2.0/JustRite-Portable-x64.zip) · [Checksums](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.2.0/JustRite-SHA256.txt) · [Release notes](https://github.com/Ahmed-Refaat1/JustRite/releases/tag/v0.2.0)

Version 0.2.0 is an unsigned preview. Windows may show an unknown publisher warning. The Windows interface, file dialogs and sample exports were tested under Wine on Linux. Testing on physical Windows hardware and pressure-sensitive pens is still needed.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/native-dark.png">
  <img alt="JustRite system architecture diagram with a searchable library of 100 hand-drawn symbols" src="docs/native-board.png">
</picture>

## Windows desktop

Install the EXE or extract the entire portable archive and run **JustRite.exe**. The app follows Windows light or dark mode by default. You can override it in **Settings**. The desktop interface and drawing engine are written in Rust. No browser, WebView2, Node.js, local server or Office installation is required for the editor.

- **Sketch** with a pressure-sensitive pencil, highlighter and eraser. Add text, images, shapes and sticky notes. Use Space and drag to pan, or scroll to zoom.
- **Diagram** with 100 searchable symbols for software architecture, data structures, UML, entity relationships, logic gates, computer architecture and more. Connect shapes with arrows and right-click a connector for relationship styles.
- **Annotate** a PDF or PPTX with the same tools. Press Ctrl+Shift+S to export. Save an editable `.justrite` file for future changes.
- **Process PDFs** with the 78-entry toolbox. The packages include qpdf, Poppler and English Tesseract OCR. Some conversions need extra programs.

[Windows guide](docs/windows.md) · [Light theme](docs/native-board.png) · [Dark theme](docs/native-dark.png) · [Feature coverage](docs/coverage.md)

![A PowerPoint slide marked with a pencil in JustRite](docs/native-slides.png)

PowerPoint previews approximate complex slides. The exported presentation retains the original slide objects and adds one transparent picture per marked slide. PDF annotations are image overlays. Redaction exports flatten all pages. Keep original documents and review output before sharing.

## Self-hosted edition

The repository also includes the separate Rust server and React/TypeScript client for live whiteboards and browser PDF workflows. This edition uses Excalidraw and PDF.js. Its collaboration features, file formats and editor differ from the desktop app.

![Self-hosted workspace](docs/workspace.png)

## Run locally

The following steps run the separate self-hosted edition for use through a browser.

Use a current stable Rust toolchain with Cargo, Node.js 22 or 24 with npm, a C compiler, pkg-config and OpenSSL development headers. The build has been tested on Linux x86-64. Run commands from the project root.

For a complete installation on Debian 13, install the following system packages in addition to Rust and Node.js.

```sh
sudo apt-get update
sudo apt-get install -y --no-remove build-essential pkg-config libssl-dev openssl qpdf poppler-utils ghostscript tesseract-ocr tesseract-ocr-eng tesseract-ocr-osd libreoffice-writer libreoffice-calc libreoffice-impress pandoc fonts-liberation
make build
./target/release/justrite
```

Visit [http://127.0.0.1:3000](http://127.0.0.1:3000). To use another address, supply it as the first argument, for example `./target/release/justrite 127.0.0.1:4000`. The server reads the client from `web/dist` relative to the working directory.

Without Make, run `npm ci` and `npm run build` in `web/`, then `cargo run --release --locked` in the repository root. Node.js is only required to build and test the client.

## First steps in the web edition

1. Open **Quarterly report.pdf** to try the editor. Draw, insert a signature, or reorganize the three pages. **Save** replaces the workspace copy. **Download** creates a separate file.
2. Open **PDF tools** and select **Merge PDF**. Choose both sample PDFs from **My files**, arrange their order, and download the result. Files submitted directly to a tool stay out of the library unless you choose to save the result.
3. Open **Product brainstorm**. Choose **Sticky note** and paste multiple lines to create a set of notes. Use the paperclip to bring in pages from a PDF. **Export** can save a PDF back to the library.
4. Open the same board in another tab to see live cursors and changes. Select your initials on the home page to change the name shown to collaborators.
5. Use **Create workflow** to save a sequence of operations on this browser. Choose the batch option to process each file separately.

[PDF editor](docs/editor.png) · [Board](docs/board.png) · [Feature coverage](docs/coverage.md) · [HTTP API](docs/api.md)

## Server configuration and privacy

| Environment variable | Behavior |
| --- | --- |
| `JUSTRITE_DATA` | Storage directory. Defaults to `.justrite` in the working directory. Use a persistent volume and back it up. |
| `JUSTRITE_EMPTY` | Set to `1` before the first run to start without example files. Leave unset to seed two PDFs and two boards. |
| `JUSTRITE_PASSWORD` | A nonempty value enables HTTP Basic authentication with username `justrite`. Leave unset only on a trusted, private instance. |

**This is one shared workspace.** Every person with access can read and modify all files, including items in the trash. A board link identifies a document within that workspace. It grants no access on its own. Display names are browser preferences, not verified identities.

Keep the default loopback binding for local use. For remote access, place an authenticated HTTPS reverse proxy in front of the app and pass WebSocket upgrades for `/api/live/`. Use HTTPS or localhost for clipboard and browser identity APIs. Run a single server process per storage directory under a low-privilege account. Isolate converters and put resource limits around the process before accepting untrusted documents. JustRite does not provide tenant isolation, antivirus scanning or encrypted storage.

Documents submitted to the server are processed there. Individual jobs use temporary directories. Workspace items persist until removed from the trash. Only use certificate signing on a trusted instance because the signing key and password go to the server. A production deployment should protect process arguments, temporary files, crash dumps, logs and backups.

## Development

- `cargo run --locked --no-default-features --features desktop --bin justrite-desktop` launches the native editor from source. The Linux test build uses X11 and requires Poppler utilities and qpdf for the PDF checks.
- `make windows` builds the 64-bit installer and portable ZIP on Linux with the [Windows build prerequisites](docs/windows.md#build-an-installer-on-linux).
- `make build` installs the locked browser dependencies, builds the static client including fonts and PDF assets, and compiles the Rust release binary.
- `make check` runs Rust formatting checks, Clippy, unit tests and the TypeScript checker. Install the rustfmt and clippy components first.
- For UI development, start the built service and run `npm run dev` in `web/`. Vite forwards API and WebSocket requests to port 3000.
- `make integration` launches a separate seeded server with disposable data. It checks processing, signs a PDF using a temporary test identity, verifies it with pdfsig, and runs Playwright. Use a Playwright Chromium installation or set `CHROMIUM_PATH=/usr/bin/chromium`. The test server uses loopback port 3599 unless `JUSTRITE_TEST_PORT` is set.

The processing checks exercise the output structure and selected properties of sample files. Always review important documents after conversion, redaction, or signing.

## Provenance

JustRite is an independent implementation informed by [Stirling-PDF v3.6.2](https://github.com/Stirling-Tools/Stirling-PDF/releases/tag/v3.6.2), commit `504c5dcb0b158356baaacbe57f36be1817730341`. It does not ship Stirling's Java server, proprietary modules, or Microsoft Whiteboard code. Microsoft Whiteboard was a feature reference. The browser drawing surface uses [Excalidraw](https://github.com/excalidraw/excalidraw) 0.18.1 under its MIT license. PDF.js is distributed under Apache-2.0. See [third-party dependencies](docs/dependencies.md).
