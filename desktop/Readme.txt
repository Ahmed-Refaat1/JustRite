JustRite 0.5.0 for Windows 10 and 11 (x64)

In setup, choose a writable folder on any drive, then click Install. The
installer remembers the folder for upgrades. Close JustRite before setup.
Use the Start menu shortcut after installation, or extract the whole portable
ZIP and launch JustRite.exe. Keep the tools folder with the executable. The
native Rust interface uses OpenGL. Update your graphics driver if needed.

The app follows Windows appearance. Use Settings to choose Light or Dark.
Click the house or JustRite logo, or press Ctrl+W, to return to Home.
Press Ctrl+K to search projects. Star a project to find it under Starred.
Click a project's trash icon and confirm Move to Trash. Open Trash in the
sidebar to restore a project or delete it permanently. This only removes
the local draft. Original documents and separate exports stay in place.

Ctrl+N starts a blank board. Find a shape by name, drag it onto the board,
then double-click to label it. Draw arrows between shapes to attach them.
Drop a shape on an arrow to split it. Hold Alt to place without connecting.
Right-click a connector for UML and database relationship styles.

P selects the pencil, M the highlighter, E the eraser, V the selection tool,
T text and S sticky notes. Hold Space and drag to pan. Scroll to zoom.
Use Ctrl+0 to fit the page. F11 toggles focus mode on a whiteboard.

Click the rainbow swatch in the bottom toolbar to choose any ink color.
Pick from the spectrum or enter a HEX or RGB value, then click Use color.
JustRite remembers up to nine recent colors. The pen cursor shows your
ink color and its tip marks where you draw.

Open or drop a PDF or PPTX. Click a thumbnail to jump. Use the arrows below
the thumbnails to move that page or slide, including its annotations.
Choose Edit text (Ctrl+E) to change existing text. Click Apply changes.
PDF text must be readable and the font must contain the replacement glyphs.
Scans may need OCR. Text changes keep the existing position and formatting.
Use short replacements and check for overlap.

Present or Shift+F5 starts at the current page. F5 starts at the beginning.
Click, press Space or use the arrows to advance. Right-click to go back.
P draws, M highlights, V resumes navigation and Esc exits. Move the pointer
to reveal presentation controls. Marks made during a show stay in the draft.

Save as (Ctrl+Shift+S) creates a separate file.
Choose .justrite to keep editing individual strokes. Ordinary PDF exports
add a transparent layer to each marked page. Redacted PDF exports flatten
every page. Editable copies retain all original content, even under marks.
PowerPoint previews are approximate. PPTX export keeps text editable and
adds an image over each marked slide. Check the result in PowerPoint.
PDF tools operate on the selected files or the original PDF. To process an
annotated version, export it first and choose that file in the toolbox.

Drafts save locally. Back up %LOCALAPPDATA%\JustRite\Studio with the app
closed. Uninstalling keeps this data. Use trusted documents and protect
local copies. This desktop edition has no server.

Open Updates on Home or in Settings. Startup checks contact GitHub once
per day when enabled. You can turn them off or check manually at any time.
Updates include previews. Choose Download and verify, then Install update
to save your draft, close the app and start setup. Check the folder. The
app verifies the installer against the release SHA-256 value. This preview
is unsigned and Windows may display a publisher warning.

Included helpers are qpdf, Poppler utilities and Tesseract with English OCR.
Ghostscript adds grayscale and PDF/A conversions. LibreOffice adds Office
conversions. Converting a PDF to PowerPoint needs Pandoc. Opening a PPTX
for annotation works without Office or Pandoc. Markdown conversion needs
Pandoc and LibreOffice. Signature reports require pdfsig.exe on PATH.
Restart JustRite after installing optional programs.

Run JustRite.exe --self-test to check the board, PowerPoint and PDF exports
on temporary samples. Read %TEMP%\JustRite-diagnostics.txt for the outcome.
See the licenses directory for third-party sources and notices.
