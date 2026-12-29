JustRite 0.4.0 is a desktop-only preview for Windows 10 and 11 x64.

**[Download the installer](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-Setup-x64.exe)** · [Portable ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-Portable-x64.zip) · [Source ZIP](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-Windows-source.zip) · [SHA-256 checksums](https://github.com/Ahmed-Refaat1/JustRite/raw/refs/heads/windows-v0.4.0/JustRite-SHA256.txt)

## Install or upgrade

Close JustRite and run setup. You can choose a writable folder on any drive. Setup remembers the folder for future upgrades. Older versions need this manual upgrade once. Your projects stay in your Windows profile.

After installing, use **Home → Updates** to check GitHub for newer releases, download a verified installer and confirm installation. Automatic startup checks run at most once a day and can be turned off. The portable copy runs directly from its extracted folder. An update from a portable copy installs a separate desktop copy.

## Edit, draw and present

- Open a PDF or PowerPoint file, select **Edit text** or press **Ctrl+E** to change existing text. Move slides or pages with the arrows below the thumbnails. Export a new copy with **Ctrl+Shift+S**.
- Press **F5** to present from the start or **Shift+F5** to present from the current page. Advance with a click or Space. Press **P** for the pen, **V** for navigation and **Esc** to exit.
- Use the whiteboard with 100 diagram symbols, pencil and highlighter tools, custom ink colors, system light and dark modes, and recoverable Trash.

![JustRite slide editor](https://raw.githubusercontent.com/Ahmed-Refaat1/JustRite/v0.4.0/docs/slides.png)

The Rust desktop app and packaging tool run without a browser or web server. JustRite reads slide data on demand, loads thumbnails as needed and limits undo history to reduce memory use. Setup uses NSIS and includes qpdf, Poppler and English Tesseract for local document processing.

## Preview limitations

Windows may warn about an unknown publisher because this build is unsigned. Windows binaries were tested under Wine on Linux. PDF editing depends on the PDF's fonts and text encoding. For scans, use OCR or add a text annotation. PowerPoint rendering can differ for complex layouts and does not play animations or video. [Read the Windows guide](https://github.com/Ahmed-Refaat1/JustRite/blob/v0.4.0/docs/windows.md).

## Installer verification

JustRite-Setup-x64.exe SHA256 fc02e83d135d121a6f759fabf7c0908e7136c106b075f43da899afea92251b14

Built from [28cf1692c93399bb9e10f4f7bf44f8238b92ec0d](https://github.com/Ahmed-Refaat1/JustRite/commit/28cf1692c93399bb9e10f4f7bf44f8238b92ec0d).
