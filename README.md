# JustRite

JustRite is a desktop app for Windows 10 and 11 x64. Draw a system diagram, edit a PDF, or present a PowerPoint deck and write on the slides while you talk. The editor, presentation controls, updater and packaging tool are written in Rust. JustRite runs without a web server or a browser.

**[Download the Windows installer](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-Setup-x64.exe)** · [Portable ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-Portable-x64.zip) · [Checksums](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-SHA256.txt) · [Release notes](https://github.com/Ahmed-Refaat1/JustRite/releases/tag/v0.4.0)

![JustRite PowerPoint editor with slide thumbnails, editing tools and a Present button](docs/slides.png)

## Install or update

Close any running copies before setup. Choose a writable folder on your preferred drive, then select **Install**. To run the portable version, extract the entire ZIP and launch **JustRite.exe**. Both versions keep projects in your Windows profile.

Choose **Updates** on Home to check GitHub, download a newer version and verify its SHA-256 checksum. Choose **Install update and close JustRite** to save the current draft and launch setup. You can turn off daily startup checks in the same panel. Versions before 0.4.0 need one manual upgrade.

Version 0.4.0 is an unsigned preview. Windows may show an unknown publisher warning. Windows builds have been tested under Wine on Linux. Physical Windows hardware and pressure-sensitive pen input still need testing.

## Edit and present

1. Choose **Edit PDF** or **Edit slides** on Home. Click a thumbnail to jump, or use the arrows under the thumbnails to move the current page or slide.
2. Click **Edit text** or press **Ctrl+E**. Change an existing text section and choose **Apply changes**. The **T** tool adds new labels. The rainbow swatch lets you use any HEX or RGB color.
3. Click **Present** to start here, or use **F5** to start at the beginning. Click or press Space to advance. Press **P** to draw, **V** to resume navigation and **Esc** to exit.
4. Press **Ctrl+Shift+S** to export a separate PDF, PPTX or editable `.justrite` copy. The source document stays intact.

[Full-screen slides](docs/presentation.png) · [PDF presentation](docs/pdf-presentation.png) · [Text editor](docs/edit-text.png) · [Project library](docs/projects.png)

PowerPoint exports retain native text and slide order, with ink added as a transparent image on each marked slide. Complex layouts may look different from PowerPoint. PDF text editing depends on the embedded text and fonts. For scans, use OCR or annotate with new text. See [feature coverage](docs/coverage.md).

## Draw and organize

- Sketch on a zoomable whiteboard with a pressure-aware pencil, highlighter, sticky notes, images and text.
- Search 100 diagram symbols and connect them with arrows, UML or entity relationships. Start with a [template](docs/home-dark.png) or a [blank board](docs/windows.md#draw-a-diagram).
- Star favorites, search with **Ctrl+K**, and move drafts to Trash for recovery or permanent deletion. JustRite follows your system appearance unless you select Light or Dark.
- Use the PDF toolbox for page organization, conversions, OCR and document processing. The package includes qpdf, Poppler and English Tesseract OCR. Optional converters are listed in the [Windows guide](docs/windows.md#pdf-tools).

## Development

Use a current stable Rust toolchain. Install the platform's graphics libraries, a C compiler, OpenSSL development files, qpdf and Poppler utilities for Linux development and tests.

```sh
cargo run --locked
make check
make integration
make windows
```

[Windows build instructions](docs/windows.md#build-an-installer-on-linux) · [Release and update format](docs/updates.md) · [Components and licenses](docs/dependencies.md)
