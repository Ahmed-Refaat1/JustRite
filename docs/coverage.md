# Desktop feature coverage

JustRite 0.5.0 is a local desktop app written in Rust. See the [Windows guide](windows.md) and [portable guide](portable.md) for the controls, installation and optional converters.

| Area | Supported | Limitations |
| --- | --- | --- |
| Projects | Previews, search, filters, favorites, sorting, templates, Trash and restore | Local drafts in the Windows profile. No shared sessions or cloud sync. |
| Whiteboards | 100 searchable symbols, nine connector styles, automatic arrow splitting and endpoint attachment, freehand pencil, highlighting, text, notes, shapes and images | Stylus pressure depends on device support. Basic Excalidraw imports can lose styling and attachments. |
| Document editing | Edit existing text, reorder slides and pages, add ink, shapes, labels and images, undo changes on the current page | Changes use the original text positions and styles. Check for overflow. Undo history resets on page changes. |
| PDF | Edit supported text operators, keep searchable text, annotate, export copies and rasterize redactions | A scan may require OCR. Some font encodings, missing glyphs, inline images and text inside embedded forms cannot be edited directly. Editing a signed PDF can invalidate the signature. |
| PowerPoint | Read PPTX, edit text runs and table text, reorder slides, export native text and slide order with transparent ink images | The preview approximates fonts, cropping, layouts, charts and SmartArt. Animations, audio, video, native PowerPoint ink and full Office authoring are outside this version. |
| Presentations | Full-screen PDF and PPTX, thumbnail navigation in the editor, shortcuts, automatic hiding of controls and live ink | One display. PowerPoint presenter notes are not shown. |
| Save and export | Autosave, editable JustRite copies, PDF and PPTX copies, PNG and SVG board exports | A JustRite file retains its complete source. PDF exports of slides or redacted documents contain rasterized pages. |
| Updates | Manual and daily startup checks, version comparison, verified platform-specific downloads, portable archives and interactive Windows setup | Windows builds are unsigned and Mac builds are ad hoc signed. The update check includes preview releases. |

## PDF toolbox

The [tool catalog](../src/studio/catalog.json) has 78 entries including editor shortcuts, a conversion picker and a workflow builder. The app runs processing on the local machine. See [dependencies](dependencies.md) for the included and optional utilities.

- Organize and extract pages, merge documents, split by page count or selection, rotate, crop and add page numbers.
- Convert supported formats, extract images or text and run English OCR. Some conversions depend on local fonts, Ghostscript, LibreOffice or Pandoc.
- Compress, repair, inspect metadata and fonts, add passwords and sign using a local PKCS #12 identity. Structural checks and signature reports do not establish trust or archival compliance.
- Run a sequence of operations or a batch. The toolbox uses selected files or the original PDF. Export edits before processing a marked copy.

## Memory and verification

Presentation archives use file-backed ZIP access. The sidebar loads visible thumbnails on demand. Large PDFs use page metadata when available. Image data is shared between undo snapshots. The history budget is 60 steps and about 16 MiB of estimated snapshot data, retaining at least the last step. The app compresses image streams per page during PDF exports. Opening and exporting large media can still require substantial resources.

In one controlled Linux debug-build comparison, opening the same synthetic two-slide PPTX containing 128 MiB of uncompressed auxiliary media gave peak resident memory of **335 MiB in 0.3.0** and **137 MiB in 0.4.0**. Each run used a fresh profile, a 1320 × 840 window, software graphics and a nine-second sample of the app process using Linux VmHWM. Update checks were disabled. Results depend on the file, operating system, driver and workload. These figures are not Windows memory requirements.

The offline suite covers document text replacement, PDF and PPTX ordering, annotation retention, editable copies, page sizing, redactions, project deletion and restoration, custom colors and update validation. The [live update test](updates.md) is separate. Verify important exports in their destination applications before sharing.
