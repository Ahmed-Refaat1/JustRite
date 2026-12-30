# Components and runtime programs

JustRite runs on Windows, Linux and macOS. The editor, PDF processing logic, updater and packaging tool are written in Rust. [Cargo.lock](../Cargo.lock) pins Rust dependencies. [The bundle manifest](../desktop/package/bundles.json) records the external downloads and checksums.

| Component | Role |
| --- | --- |
| [eframe and egui](https://github.com/emilk/egui), [egui-phosphor](https://github.com/amPerl/egui-phosphor) and [rfd](https://github.com/PolyMeilex/rfd) | Desktop window, controls, icons and file dialogs |
| [resvg](https://github.com/linebender/resvg), [roxmltree](https://github.com/RazrFalcon/roxmltree) and zip | Native rendering and PowerPoint document parts |
| [lopdf](https://github.com/J-F-Liu/lopdf) and [image](https://github.com/image-rs/image) | PDF object manipulation, raster processing, sample PDFs and image layers |
| [rust-openssl](https://github.com/sfackler/rust-openssl) and vendored OpenSSL | PKCS #12 import and detached signature generation |
| [ureq](https://github.com/algesten/ureq), rustls, rustls-native-certs, semver and OpenSSL | HTTPS update checks, version comparison and download integrity checks |
| [Inter](https://rsms.me/inter/) and [Caveat](https://github.com/impallari/Caveat), SIL OFL | Workspace and handwriting fonts |

The Linux and Mac builds include the [Hayro](https://github.com/LaurenzV/hayro) Rust PDF rasterizer and its embedded resources for use without external tools. They support additional local command-line utilities when installed. The Linux archive includes libxkbcommon-x11 and libxcb-xkb with their license notices. The [Windows package](windows.md) uses NSIS for per-user setup. It includes standalone qpdf, Poppler and Tesseract tools. Bundled third-party notices and the Poppler source archive are in the installed licenses directory.

The desktop app invokes these programs locally when needed. Install optional converters separately. Only allow trusted users to write to the installation directory.

| Program | Operations |
| --- | --- |
| qpdf 12 | Merge, rotate, split, extract, page layout order, encryption and permissions, attachments, overlays, optimization and validation |
| Poppler utilities | Page rendering, PDF information, fonts, signature inspection, text and embedded image extraction, HTML export |
| Ghostscript 10 | Compression, grayscale, archive settings and repair |
| Tesseract 5 with eng and osd data | OCR and automatic rotation |
| LibreOffice with Writer, Calc and Impress | Office conversion through headless soffice |
| Pandoc | Markdown import and PowerPoint export |

Programs and libraries have their own distribution terms. The source archive excludes locally installed tools, dependency caches, local projects and credentials.
