# JustRite on Linux and macOS

JustRite is a local desktop editor. Download a package from [GitHub Releases](https://github.com/Ahmed-Refaat1/JustRite/releases). The whiteboard, slide editor, full-screen presentations, PDF viewing, supported text edits and annotations work without Office or an external PDF program.

## Linux

Extract `JustRite-Linux-x86_64.tar.gz` to a directory you can write to. Launch **JustRite** inside the extracted folder. The executable can be moved independently. It needs a desktop session with OpenGL and either Wayland or X11. File dialogs use the desktop portal.

```sh
tar -xzf JustRite-Linux-x86_64.tar.gz
./JustRite/JustRite
```

Local drafts live under `$XDG_DATA_HOME/JustRite/Studio`, normally `~/.local/share/JustRite/Studio`. To carry a library on a writable drive, set `JUSTRITE_DATA` to an absolute directory there before starting the app.

## macOS

Extract `JustRite-macOS-universal.zip` and drag **JustRite.app** to Applications or another folder. The universal app contains Apple silicon and Intel code. It has an ad hoc signature and is not Apple notarized. macOS may require approval in **System Settings → Privacy & Security**. Verify your download before opening it. Use **Open file** inside JustRite or drag a document onto the window.

Use Command for the shortcuts shown as Ctrl in the [editor guide](windows.md). On keyboards with media keys, you may need Fn with F5. Drafts live in `~/Library/Application Support/JustRite/Studio`.

## Drawing and documents

Drop a shape onto a connector to insert it between the two ends. The highlighted connector splits and follows the shape as it moves. Drop on a loose end to attach it. Hold Alt (Option on Mac) to place a symbol without joining. Undo reverses the drop in one step.

Use **Save as** to transfer editable `.justrite` projects between computers. Copies of annotated slides and PDFs include the original document. Keep the original file separately for backup.

## Optional utilities

The built-in Rust renderer handles PDF previews when Poppler is absent. If installed, Poppler provides previews, text extraction and more PDF tools. Additional operations may need qpdf, Tesseract, Ghostscript, LibreOffice or Pandoc. Only install the tools you use. The app looks in absolute directories on PATH, standard system folders and common Mac package manager locations.

- Debian and Ubuntu users can install common tools with `sudo apt install qpdf poppler-utils tesseract-ocr`.
- Mac users with Homebrew can use `brew install qpdf poppler tesseract`.

## Updates

Choose **Home → Updates**. The app checks the matching package for the current operating system. Download and verify the archive, save it, quit, and extract the replacement. Settings and drafts stay in your profile. The daily startup check is optional.

## Build

Use stable Rust, a C toolchain, Perl, Make and the optional qpdf and Poppler command-line utilities for full document tests.

- On Linux run `make linux`. The native architecture and system C library affect compatibility.
- On a Mac install Xcode Command Line Tools, run `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, then run `make macos-universal`.

Both targets extract and test the archive before saving it under `target/portable`. The Mac target checks both architectures, system library references and the app signature.
