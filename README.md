# JustRite

JustRite is a desktop app for Windows, Linux and macOS. Draw a system diagram, edit a PDF, or present a PowerPoint deck and write on the slides while you talk. The editor, presentation controls, updater and packaging tool are written in Rust. JustRite runs without a web server or a browser.

## Download JustRite 0.5.0

| Platform | Download | Start |
| --- | --- | --- |
| Windows 10 and 11 x64 | [Installer](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.5.0/JustRite-Setup-x64.exe) · [Portable ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.5.0/JustRite-Portable-x64.zip) | Choose a writable install folder or extract the ZIP and run JustRite.exe. |
| Linux x86-64, glibc 2.35+ | [Portable archive](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-Linux-x86_64.tar.gz) | Extract it and run JustRite in the folder. |
| macOS, Apple silicon and Intel | [Universal app](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-macOS-universal.zip) | Extract the ZIP and move JustRite.app to Applications or another folder. |

[Checksums](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/portable-v0.5.0/JustRite-SHA256.txt) · [Release notes](https://github.com/Ahmed-Refaat1/JustRite/releases/tag/v0.5.0) · [Linux and macOS guide](docs/portable.md) · [Windows guide](docs/windows.md)

![JustRite PowerPoint editor with slide thumbnails, editing tools and a Present button](docs/slides.png)

## Insert a shape into an arrow

Drag a symbol from the library or move an existing symbol onto an arrow. When the connector lights up, release to split it. Both sections follow the shape when you move it. Drop onto an unconnected end to attach just that end. Hold Alt (Option on Mac) to skip the connection. Undo restores the previous diagram in one step.

[Download a sample board](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/main/docs/Request-routing.justrite) and drag **Cache** onto the Client → API server arrow. [See how it looks after moving the connected shapes](docs/diagram-linux.png).

![Linux whiteboard highlighting an arrow as a Cache symbol is dragged over it](docs/insert-linux.png)

## Updates and project files

Choose **Updates** on Home to check GitHub and verify a newer download. The Windows installer remembers the chosen location. On Linux and macOS save the verified archive, close JustRite and extract the new copy. Daily checks are optional. Drafts live in your profile. Use **Save as** and choose an editable `.justrite` file to move a project to another computer.

These are preview builds. Windows may report an unknown publisher. The Mac app has an ad hoc signature and is not Apple notarized. Check the download against the published SHA-256 list.

## Edit and present

Use Command for Ctrl shortcuts on a Mac.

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
- Use the PDF toolbox for page organization, conversions, OCR and document processing. Windows bundles qpdf, Poppler and English Tesseract OCR. On Mac and Linux a built-in Rust PDF renderer works without these optional programs. Optional converters are listed in the [Windows guide](docs/windows.md#pdf-tools).

## Development

Use a current stable Rust toolchain. Install the platform's graphics libraries, a C compiler, Perl, Make, qpdf and Poppler utilities for Linux development and tests.

```sh
cargo run --locked
make check
make integration
make linux
```

For the other packages use `make macos-universal` on a Mac or `make windows` on Linux with the Windows cross-compiler.

[Windows build instructions](docs/windows.md#build-an-installer-on-linux) · [Release and update format](docs/updates.md) · [Components and licenses](docs/dependencies.md)
