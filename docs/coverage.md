# Feature coverage

JustRite runs as a Windows desktop app or a self-hosted workspace. The [tool index](api.md#processing-index) lists the exact processing operations. The catalog has 78 entries, including individual editing modes, a format picker and a workflow builder. The reference for the PDF workflows is the [Stirling-PDF v3.6.2 editor registry](https://github.com/Stirling-Tools/Stirling-PDF/blob/v3.6.2/frontend/src/editor/core/data/useTranslatedToolRegistry.tsx).

## Windows 0.3 desktop

The [Windows guide](windows.md) describes the native Rust editor. The PDF processing engine and catalog are shared. The desktop app has its own board, document viewer, shape library, project manager and workflow controls. It can edit individual marks on PDFs and PowerPoint slides in local drafts. It does not implement all of the browser editor or any live sessions.

| Feature | Desktop behavior |
| --- | --- |
| Home | Project previews and list, title search, project types, favorites, sorting, templates, Trash, restore and permanent deletion of local drafts |
| Ink | Pen and highlighter cursors, custom colors from the spectrum, HEX and RGB entry, nine recent colors and recoloring of selected marks |
| Board | 100 searchable symbols across nine groups, hand-drawn outlines, five starter templates, pressure-aware pencil, marker, text, notes, images, object editing and connected shapes |
| Saving | Local autosave and editable native files. Board export to PNG, SVG or an image-based PDF. Basic Excalidraw import is approximate. |
| Documents | Multi-page ink and shapes, text overlays, slide navigation, annotated PDF and PPTX copies. Full-fidelity Office rendering and conversion to native PowerPoint ink are outside this preview. |
| Privacy | Editable files preserve their source. PDF exports containing a redaction box are fully rasterized. A filled shape or highlighter does not remove text. |
| Collaboration | Use the separate browser edition for shared boards, live cursors, reactions, votes and timers. |

## Browser PDF workflows

| Area | Available | Limits |
| --- | --- | --- |
| Reading and editing | Thumbnails, page navigation, find text, zoom, print, freehand ink, highlights, lines, rectangles, ellipses, text, image placement, erasing added marks, undo and redo | Ink and other additions become page overlays on save. Undo history is local to the open editor. |
| Text and forms | Overlay new text, replace horizontal text runs, locate widget bounds, add check marks and fill visible fields | Replacement covers the old line and flattens all pages. Complex layouts, rotated text, exact font matching, editable field values and automatic form detection are incomplete or unavailable. |
| Pages | Page ordering and duplication, splitting by count, chapter or size, page extraction and removal, margin crop, rotation, scaling, page numbers, booklet, multiple pages per sheet, overlay and long-page layout | Cropping only changes the visible region. Layout operations can discard interactive features, outlines, tags and rotation metadata. Splitting by size can yield more parts than necessary. |
| Conversion | Images, Office documents, Markdown, PNG, JPEG, DOCX, PPTX, CSV, text, HTML and PDF archiving settings | PowerPoint slides contain page images. Table detection uses whitespace. Office conversion depends on fonts and import filters. Validate archival output independently. No URL fetching, video or e-book conversion. |
| Optimization | Compression, linearization, repair, OCR, blank detection, orientation detection, color and contrast operations, splitting scans into tiles | Install the matching Tesseract language packs. Scan detection uses heuristics. Some conversions rasterize pages and can change their physical dimensions. |
| Signing | Draw or type a visual signature. Use a PKCS #12 identity for a separate digital signing operation. Inspect signatures with pdfsig. | Certificate signing creates an invisible detached signature on an unsigned file. Later edits invalidate it. Trust depends on the certificate chain. No hardware tokens, timestamp authority, additional signatures or participant routing. |
| Privacy | Password protection, authorized unlocking, permissions, removal of common PDF features, manual redaction | Redaction creates an image-only output. Inspect every marked area. The original stays in the workspace if you download a copy. Sanitization is best effort. There is no automated sensitive-data detection. |
| Inspection | Text diff, fonts, script listing, metadata, structural check, tags and accessibility indicators | These checks cannot certify compliance or safety. They do not include visual diffing or AI classification. |
| Automation | Batch uploads, ZIP results, ordered API pipelines and locally stored workflow recipes | No watch folders, distributed job queue, tenant-specific keys, cloud-drive synchronization or webhook delivery. |

## Browser boards

| Area | Available | Limits |
| --- | --- | --- |
| Canvas | Excalidraw drawing, shapes, text, arrows, freehand strokes, connectors, images, groups, frames, pan, zoom, undo, redo and a local element library | The editor is the embedded open-source Excalidraw component. External library catalogs can require network access. |
| Planning | Colored sticky notes, one note per pasted line, brainstorm, app wireframe, kanban and retrospective templates | No Microsoft template catalog, automatic note clustering, handwriting conversion, physical ruler or AI assistant. |
| Collaboration | Board links, cursors, comments on objects, votes, reactions, a meeting timer, live scene updates and frame presentation | One trusted workspace. Reactions and timers go to connected clients. Votes are informal. Presentation is local. Concurrent edits to the same object can conflict. There is no end-to-end encryption, offline sync, guest role or version history. |
| Interchange | Import Excalidraw or JustRite files. Place PDF pages on a board. Export to Excalidraw, PNG, SVG or an image-based PDF. | Save the JustRite file from the library to retain comments and votes. The portable Excalidraw export contains the drawing. PDF pages on a board are images. There is no Microsoft Whiteboard file import. |

## Platform boundaries

The interface is English. The [Windows desktop app](windows.md) keeps boards local and replaces shared links with editable file copies. Live sharing requires the self-hosted Rust service. Some Windows conversions require optional programs. Native macOS, Linux and mobile packages, Stirling API compatibility, Microsoft Teams and OneDrive integration, SSO, enterprise provisioning, granular access control, audit dashboards, hosted AI and paid services are outside this implementation. No upstream proprietary components are included.

## Verification

The test commands in the [README](../README.md#development) cover Rust checks, PDF and conversion jobs, a signature verified with an ephemeral self-signed test identity, and browser sessions in Chromium. Browser coverage includes a two-session board edit, PDF-to-board import, board-to-PDF export, PDF search and signatures, merge, persistent annotations, redaction, page reorganization, stale revisions, trash and phone-width layouts. Passing these checks does not demonstrate complete feature parity or fidelity for all third-party documents.
