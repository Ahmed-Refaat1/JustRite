# JustRite for Windows

## Getting started

Use 64-bit Windows 10 or 11 with a current OpenGL graphics driver. These preview builds are unsigned, so Windows may show an unknown publisher warning.

- **Installer** — Close running copies, run `JustRite-Setup-x64.exe` and open JustRite from Start. Choose a writable folder on any drive. Setup defaults to `%LOCALAPPDATA%\Programs\JustRite` on first use and remembers the last installation folder for upgrades. It adds Start and desktop shortcuts and registers **Open with** for PDF, PPTX, JustRite and Excalidraw files. Your default apps stay unchanged.
- **Portable ZIP** — Extract the entire `JustRite-Portable-x64.zip` and run `JustRite\JustRite.exe`. Keep the adjacent tools folder. Both builds store local drafts in your Windows profile.

The native editor uses Rust with egui, eframe and resvg. The Windows package has no JavaScript client, browser runtime or local HTTP service. It comes with fonts, an icon set and separate PDF processing utilities. PowerPoint preview and annotation work without installing Office.

![Choose a folder on the install location screen](installer.png)

## Updates

Open **Updates** on Home, or open **Settings → Check for updates**. The app checks GitHub at startup at most once per day by default. Clear the startup checkbox for manual checks only. You can use the editor offline.

For a newer release, select **Download and verify update**. When verification finishes, select **Install update and close JustRite**. The app saves the active draft and launches Windows setup. Confirm the folder and follow the installer. Portable users can install a separate copy or download and extract the new portable ZIP. A manual check includes preview releases. See [how verification works](updates.md).

## Manage projects

JustRite starts on **Home** unless you open a file directly. Start a new board, annotate a PDF or open a presentation from the three shortcuts. Click the house or the JustRite logo, or press **Ctrl+W**, to return to the library.

![Home showing previews of a presentation, a PDF and a whiteboard](projects.png)

- Press **Ctrl+K** to search by title. Choose a project type in the sidebar to narrow the results. Switch between previews and a list or sort by name and last edit.
- Click a star on a card or row to keep that project in **Starred**.
- Click the trash icon on a project and confirm **Move to Trash**. The project and its annotations stay together in the local **Trash**.
- In **Trash**, click the curved arrow to restore the project. To remove it for good, click the trash icon and confirm **Delete permanently**. This removes the local draft, its cached pages and its imported copy. Original files and separately saved exports stay on disk.

[Light Home](home-light.png) · [Dark Home](home-dark.png)

## Choose an ink color

Choose **Pencil** or **Highlighter** and click the rainbow swatch in the bottom toolbar. Drag the hue slider, then pick a shade in the square. You can also enter a HEX value such as `#D20F89` or edit the red, green and blue channels. Click **Use color** to apply it. The same picker can recolor selected marks.

![Custom color picker with a spectrum, HEX field and RGB channels](custom-color.png)

JustRite remembers your last nine custom colors across boards, PDFs and slides. Custom colors keep their selected RGB values when the theme changes. The [pen cursor](pen-cursor.png) shows your current ink, with its tip at the drawing point. The highlighter has a flat tip and translucent ink.

## Draw a diagram

1. Choose **Service architecture** on Home, press **Ctrl+N** for a blank board, or open **Templates** in the sidebar. The examples include service architecture, brainstorming, app wireframes, a kanban board and a retrospective.
2. Open the shapes sidebar and look up a symbol such as cache, gateway, queue, DNS, linked list or flip-flop. Drag it over the canvas or click it, then click the canvas. Drag to specify the size. Hold Shift to constrain dimensions.
3. Double-click a node to give it a label. Use Shift+Enter for another line. Select **Arrow** and drag from one node to another. Drop a shape on the highlighted arrow to split it, or on a loose endpoint to attach it. Hold Alt to skip automatic connection. Move a node to see both arrows follow it. Press Ctrl+Z once to undo a drop. Right-click the connector to choose an elbow, dashed line, two-way arrow, inheritance, composition, aggregation or one-to-many relationship.
4. Choose the pencil and a width. Supported input devices supply pressure. Mouse strokes taper at the ends and change weight with movement. The settings menu offers System, Light and Dark appearances. The board adjusts its native palette while slide and page colors stay unchanged.
5. Use **Save as** to create an editable `.justrite` copy, a PNG, an SVG or an image-based PDF. The exported board uses a white background. SVG viewers need Caveat and Inter or will substitute available fonts.

## Edit and present documents

Click **Edit slides** or **Edit PDF** on Home. The left panel shows slide or page thumbnails. Its **Shapes** tab opens the symbol library. Click a thumbnail to jump to it. The up and down arrows below the list move the selected page, its annotations and its edits together. Use the opposite arrow to reverse a move.

![Slide thumbnails and the document toolbar](slides.png)

Click **Edit text** or press **Ctrl+E**. Find the relevant line and type a replacement. **Reset** restores the source text for that line. **Apply changes** saves edits in the draft. Undo and redo work on the current page until you switch pages. Use short replacements because text keeps the original formatting and can overlap nearby content.

![Edit an existing PDF title](edit-text.png)

- In a presentation, each text section corresponds to an editable text run, including supported table cells. A phrase with different formatting can span multiple entries.
- In a PDF, editing depends on the text operators and available font glyphs. A missing glyph, custom encoding, embedded form or image can prevent direct editing. The **Text** tool adds a new label. Scans may require OCR.
- Keep a separate editable draft. Replacing text does not securely redact sensitive data.

### Full-screen presentation

**Present**, **Shift+F5** and **F11** start at the current slide or PDF page. **F5** starts at the beginning. Move the pointer to reveal the presentation toolbar.

![Full-screen view with live ink and presentation controls](presentation.png)

| During a show | Action |
| --- | --- |
| Click, Enter, Space, Right, Down or Page Down | Advance. Moving past the final page ends the show. |
| Right-click, Left, Up or Page Up | Go back |
| Home or End | Jump to the first or last page |
| P, M or E | Use the pencil, highlighter or eraser |
| V | Return to click navigation |
| Esc | Leave the show and continue editing |

[Presenting a PDF](pdf-presentation.png) works the same way. Ink added during a show stays in the draft. Slide animations and media playback are unavailable.

### Save a copy

Use **Ctrl+S** to save the local draft or **Ctrl+Shift+S** to export a separate copy. Choose a new filename when saving an export.

- **PDF** — Saves text edits and page order, then adds a transparent image over each marked page. PDF text usually remains selectable. Marks are separate editable objects only in the JustRite draft. Editing a digitally signed document can invalidate its signature. Unlock password-protected files with an authorized password before opening them.
- **PowerPoint** — Reads slide order, basic text and colors, pictures, common shapes and tables directly from the PPTX. Fonts, wrapping, cropping, charts, SmartArt, templates and complex layouts can differ. The viewer does not play animations or video. PPTX export writes the new text and slide order, preserves unrelated parts and adds one transparent picture on each marked slide. Check positioning in PowerPoint. Exporting slides to PDF uses images of the preview.
- **Editable copy** — A document `.justrite` contains the original document and local marks. Use this for revising notes later. It also includes the page order and native text edits. Use version 0.4.0 or newer to keep these changes.
- **Redaction** — Use **PDF tools → Redact PDF**. Draw rectangles with margins over sensitive content. Saving as PDF rasterizes every page and removes the underlying text. Ordinary filled shapes and highlights do not redact. The local project and editable exports retain the complete original. Inspect the final PDF before sharing.

The PDF toolbox can take the original PDF or files selected from disk. To use a marked copy for another conversion, export that copy first. Some operations, including PDF rendering, depend on bundled helper programs. Files are limited to 256 MB. Long or graphics-heavy documents can take substantial time and memory.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+K, Ctrl+W | Search projects or return to Home |
| Ctrl+N, Ctrl+O | Start a board or open a file |
| V, H | Select or pan |
| P, M, E | Pencil, highlighter or eraser |
| R, O, A, L | Rectangle, ellipse, arrow or line |
| T, S | Text or sticky note |
| Ctrl+Z, Ctrl+Y | Undo or redo on the active page |
| Ctrl+C, Ctrl+V, Ctrl+D | Copy, paste or duplicate a selected object inside the editor |
| Space and drag, mouse wheel, Ctrl+0 | Pan, zoom or fit the content |
| Ctrl+E | Edit text on this page or slide |
| F5, Shift+F5 | Present from the beginning or the current page |
| F11, Escape | Enter or leave full screen for documents or focus mode for boards |

## Local data and privacy

Close JustRite and back up `%LOCALAPPDATA%\JustRite\Studio`. It holds draft metadata, imported documents, page previews and settings. The `JUSTRITE_DATA` environment variable overrides this location. Uninstalling keeps your data. Use trusted files, avoid opening one draft in multiple windows at once and protect local copies. Local storage is unencrypted.

The old `Workspace` folder stays in place. **Earlier projects** can import older workspace PDFs and basic board scenes as new drafts. Excalidraw import is best effort. It can lose groups, rotations, styling, attachments, connector bindings and collaboration metadata. Keep originals and export a reference image before migrating complex boards.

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

Use a current stable Rust and Cargo toolchain, curl, CMake, Perl, Make, a C compiler, an x64 MinGW-w64 cross toolchain with windres, 7-Zip with NSIS extraction and NSIS 3.11 with amd64-unicode support. On Debian 13 the Windows packaging tools are available as `gcc-mingw-w64-x86-64-posix`, `binutils-mingw-w64-x86-64`, `7zip`, `nsis` and `nsis-common`. Run from the repository root.

```sh
rustup target add x86_64-pc-windows-gnu
make windows
```

The build compiles the desktop app with vendored OpenSSL. The Rust packaging tool verifies checksums for each separately downloaded runtime or license. It collects notices, selects helper programs and their DLL dependencies, and creates both files under `target/windows/`. Set `SEVENZIP` to a custom 7z executable or `JUSTRITE_BUNDLES` to a cache of the pinned downloads. The source archive excludes dependency caches and built binaries.

## Verify a build

Run the following in PowerShell from the installed or extracted folder. The self-test works in an isolated temporary workspace, draws all library symbols, saves pencil pressure and custom colors, moves a sample draft to Trash and restores it, edits text in a PDF and presentation, reorders them and verifies the exported files with qpdf and Poppler.

```powershell
$run = Start-Process .\JustRite.exe -ArgumentList '--self-test' -Wait -PassThru
$run.ExitCode
Get-Content "$env:TEMP\JustRite-diagnostics.txt"
```

An exit code of zero means the diagnostics passed. The self-test does not open the interface. On Windows also check the window, Ctrl + O, Save As, the theme setting, stylus pressure, opening files from Explorer, and reopening a saved board after restarting.
