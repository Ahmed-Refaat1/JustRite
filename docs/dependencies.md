# Components and runtime programs

The Windows app uses a Rust interface and a Rust document engine. The web edition uses a Rust service and a browser interface. [Cargo.lock](../Cargo.lock) and [package-lock.json](../web/package-lock.json) pin direct and transitive dependencies. When packaging compiled artifacts, preserve upstream notices for included libraries, fonts, and assets.

| Component | Role |
| --- | --- |
| [eframe and egui](https://github.com/emilk/egui), [egui-phosphor](https://github.com/amPerl/egui-phosphor) and [rfd](https://github.com/PolyMeilex/rfd) | Desktop window, controls, icons and file dialogs |
| [resvg](https://github.com/linebender/resvg), [roxmltree](https://github.com/RazrFalcon/roxmltree) and zip | Native rendering and PowerPoint document parts |
| [Axum](https://github.com/tokio-rs/axum), [Tokio](https://tokio.rs/) and Tower HTTP | HTTP routing, WebSockets, static assets, service limits |
| [lopdf](https://github.com/J-F-Liu/lopdf) and [image](https://github.com/image-rs/image) | PDF object manipulation, raster processing, sample PDFs and image layers |
| [rust-openssl](https://github.com/sfackler/rust-openssl) and OpenSSL 3 | PKCS #12 import and detached signature generation |
| [Excalidraw](https://github.com/excalidraw/excalidraw), MIT | Browser canvas, editor tools, fonts, shape reconciliation and graphic export |
| [PDF.js](https://github.com/mozilla/pdf.js), Apache-2.0 | Browser PDF display, text extraction and page previews |
| [React](https://react.dev/), MIT and [Lucide](https://lucide.dev/), ISC | Web UI and icons |
| [Inter](https://rsms.me/inter/) and [Caveat](https://github.com/impallari/Caveat), SIL OFL | Workspace and handwriting fonts |

The [Windows package](windows.md) uses NSIS for per-user setup. It includes standalone qpdf, Poppler and Tesseract tools. Bundled third-party notices and the Poppler source archive are in the installed licenses directory.

The server invokes the following programs on the host. Configure them on PATH. A locally installed executable in `.bin/` under the project root takes precedence. Only trusted administrators should be able to write to the installation directory.

| Program | Operations |
| --- | --- |
| qpdf 12 | Merge, rotate, split, extract, page layout order, encryption and permissions, attachments, overlays, optimization and validation |
| Poppler utilities | Page rendering, PDF information, fonts, signature inspection, text and embedded image extraction, HTML export |
| Ghostscript 10 | Compression, grayscale, archive settings and repair |
| Tesseract 5 with eng and osd data | OCR and automatic rotation |
| LibreOffice with Writer, Calc and Impress | Office conversion through headless soffice |
| Pandoc | Markdown import and PowerPoint export |

Programs and libraries have their own distribution terms. The source archive excludes locally installed tools, dependency caches, generated browser bundles, uploaded files and credentials.
