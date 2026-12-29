"""Build an x64 Windows setup program and a portable folder from the release build."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-gnu"
OUT = ROOT / "target/windows"
CACHE = Path(os.environ.get("JUSTRITE_BUNDLES", OUT / "cache")).resolve()
CARGO = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
ARCHIVER = os.environ.get("SEVENZIP", "7z")
DATA = "https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/"
# SHA-256 pins protect both downloads and repeated builds from a shared cache.
ASSETS = {
    "qpdf.zip": (
        "https://github.com/qpdf/qpdf/releases/download/v12.4.4/qpdf-12.4.4-mingw64.zip",
        "d169daa7986b9da34e336e6f8be10b873f65ae39cf280658f16e168230c00f7f"),
    "qpdf-license.txt": (
        "https://raw.githubusercontent.com/qpdf/qpdf/v12.4.4/LICENSE.txt",
        "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
    "poppler.zip": (
        "https://github.com/oschwartz10612/poppler-windows/releases/download/v26.09.0-0/Release-26.09.0-0.zip",
        "7a6f256a0ddf7536182246a5733331bf4677cbcc34f4663774947ad34556c8d0"),
    "poppler-src.tar.xz": (
        "https://poppler.freedesktop.org/poppler-26.09.0.tar.xz",
        "8059eadb6805340768f138c465b57f8164c92b4a0773c37ef031ea6c0d987b2e"),
    "tesseract.exe": (
        "https://github.com/tesseract-ocr/tesseract/releases/download/5.5.6/tesseract-ocr-w64-setup-5.5.6.20261219.exe",
        "094084a2c183be3b2d834ae5e15a942ebb85695ea164b1364e50d650c931d7e8"),
    "eng.traineddata": (DATA + "eng.traineddata",
        "7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2"),
    "osd.traineddata": (DATA + "osd.traineddata",
        "9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff"),
    "webview2.zip": (
        "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3650.58/microsoft.web.webview2.1.0.3650.58.nupkg",
        "911a472128c82ac8baa0c486c23342cc9dd6e7dc50d754e676726642ca065c60"),
    "excalidraw.license": (
        "https://raw.githubusercontent.com/excalidraw/excalidraw/v0.18.1/LICENSE",
        "1352d204fdb90d5e482c13139d848bc2c9300a9a7de358a0a558a23e72d0d8be"),
}


def download():
    CACHE.mkdir(parents=True, exist_ok=True)
    for name, (url, expected) in ASSETS.items():
        path = CACHE / name
        if not path.exists():
            with tempfile.NamedTemporaryFile(dir=CACHE, delete=False) as tmp:
                subprocess.run(["curl", "-fsSL", "--retry", "3", url], stdout=tmp, check=True)
            tmp_path = Path(tmp.name)
            if hashlib.sha256(tmp_path.read_bytes()).hexdigest() != expected:
                raise ValueError("Download checksum mismatch for " + name)
            tmp_path.replace(path)
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError("Cached file checksum mismatch for " + name)


def programs(source, dest, names):
    """Include all DLL imports reachable from the selected tools in their own directory."""
    dest.mkdir(parents=True, exist_ok=True)
    files = {p.name.lower(): p for p in source.iterdir()}
    pending = [name + ".exe" for name in names]
    seen = set()
    while pending:
        key = pending.pop().lower()
        if key in seen or key.startswith("api-ms-win-") or key == "ucrtbase.dll":
            continue  # Windows 10+ provides the Universal CRT
        if key not in files and key.endswith(".dll"):
            continue  # system library
        seen.add(key)
        binary = files[key]
        shutil.copy2(binary, dest / binary.name)
        output = subprocess.check_output(["x86_64-w64-mingw32-objdump", "-p", binary])
        pending.extend(re.findall(r"DLL Name:\s+([^\s]+)", output.decode(errors="replace")))


def notices(dest):
    dest.mkdir()
    with (dest / "Sources.txt").open("w", encoding="utf8") as f:
        print("JustRite uses separate command-line programs for PDF processing and OCR.", file=f)
        print("See the bundled Poppler source archive, GPLv2 and data file notices.", file=f)
        print("Poppler Windows builds https://github.com/oschwartz10612/poppler-windows", file=f)
        print("Additional sources https://github.com/conda-forge/poppler-feedstock", file=f)
        print("Tesseract https://github.com/tesseract-ocr/tesseract/tree/5.5.6", file=f)
        print("qpdf https://github.com/qpdf/qpdf/tree/v12.4.4\n", file=f)
        for url, digest in ASSETS.values():
            print(url, digest, "", sep="\n", file=f)
    for name in ["excalidraw.license", "qpdf-license.txt", "poppler-src.tar.xz"]:
        shutil.copy2(CACHE / name, dest / name)
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", TARGET, "--features", "desktop"], cwd=ROOT))
    npm = json.loads((ROOT / "web/package-lock.json").read_text())["packages"]
    libs = [(p["name"], p["version"], p["license"], Path(p["manifest_path"]).parent)
            for p in meta["packages"] if p["name"] != "justrite"]
    libs.extend((key.split("node_modules/")[-1], p["version"], p.get("license"), ROOT / "web" / key)
                for key, p in npm.items() if key and not p.get("dev") and "version" in p)
    with (dest / "Libraries.txt").open("w", encoding="utf8") as f:
        print("Rust and JavaScript dependency inventory, including build dependencies\n", file=f)
        for name, version, license_id, root in sorted(libs, key=lambda row: row[0]):
            print("\n\n----", name, version, license_id or "", "----\n", file=f)
            if not root.is_dir():
                continue
            for entry in sorted(root.iterdir()):
                if entry.name.lower().startswith(("license", "copying", "notice", "ofl")) and entry.is_file():
                    print(entry.read_text(errors="replace"), file=f)
            if name == "openssl-src":
                print((root / "openssl/LICENSE.txt").read_text(), file=f)


def stage(tmp, app):
    app.mkdir()
    executable = app / "JustRite.exe"
    shutil.copy2(CARGO / TARGET / "release/justrite.exe", executable)
    subprocess.run(["x86_64-w64-mingw32-strip", "--strip-debug", executable], check=True)
    shutil.copy2(ROOT / "desktop/Readme.txt", app)
    shutil.copytree(ROOT / "web/dist", app / "web/dist")
    licenses = app / "licenses"
    notices(licenses)
    with zipfile.ZipFile(CACHE / "webview2.zip") as package:
        (app / "WebView2Loader.dll").write_bytes(package.read("build/native/x64/WebView2Loader.dll"))
        for name in ["LICENSE.txt", "NOTICE.txt"]:
            (licenses / ("WebView2-" + name)).write_bytes(package.read(name))
    for name in ["qpdf.zip", "poppler.zip"]:
        with zipfile.ZipFile(CACHE / name) as archive:
            for member in archive.namelist():
                if "/bin/" in member or "/share/poppler/" in member:
                    archive.extract(member, tmp)
    tools = app / "tools"
    programs(tmp / "qpdf-12.4.4-mingw64/bin", tools / "qpdf/bin", ["qpdf"])
    pop = tmp / "poppler-26.09.0"
    programs(pop / "Library/bin", tools / "poppler/Library/bin",
             ["pdfinfo", "pdftotext", "pdfimages", "pdftoppm", "pdftohtml", "pdffonts"])
    shutil.copytree(pop / "share/poppler", tools / "poppler/Library/share/poppler")
    shutil.copy2(pop / "share/poppler/COPYING.gpl2", licenses / "Poppler-GPL2.txt")
    tess = tmp / "ocr"
    subprocess.run([ARCHIVER, "x", "-y", "-o" + str(tess), CACHE / "tesseract.exe"],
                   stdout=subprocess.DEVNULL, check=True)
    ocr = tools / "tesseract"
    programs(tess, ocr, ["tesseract"])
    shutil.copytree(tess / "doc", licenses / "Tesseract")
    shutil.copytree(tess / "tessdata/configs", ocr / "tessdata/configs")
    shutil.copy2(tess / "tessdata/pdf.ttf", ocr / "tessdata")
    for lang in ["eng", "osd"]:
        shutil.copy2(CACHE / (lang + ".traineddata"), ocr / "tessdata")


def package(tmp, app):
    files = sorted(p for p in app.rglob("*") if p.is_file())
    directories = sorted((p for p in app.rglob("*") if p.is_dir()), reverse=True)
    size = sum(f.stat().st_size for f in files)
    print(f"Staged {len(files)} files, {size // (1024**2)} MiB", flush=True)
    portable = OUT / "JustRite-Portable-x64.zip"
    with zipfile.ZipFile(portable, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
        for path in files:
            archive.write(path, path.relative_to(app.parent))
    remove = tmp / "remove.nsh"
    with remove.open("w", encoding="utf8") as f:
        for path in files + directories:
            relative = str(path.relative_to(app)).replace("/", "\\").replace("$", "$$")
            print(("Delete" if path.is_file() else "RMDir") + ' "$INSTDIR\\' + relative + '"', file=f)
    output = OUT / "JustRite-Setup-x64.exe"
    subprocess.run(["makensis", "-V2", "-DSTAGE=" + str(app), "-DOUTPUT=" + str(output),
                    "-DSIZEKB=" + str(size // 1024), "-DREMOVE_LIST=" + str(remove),
                    "installer.nsi"], cwd=ROOT / "desktop", check=True)
    for archive in [portable, output]:
        print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True, parents=True)
    download()
    with tempfile.TemporaryDirectory(dir=OUT) as work:
        tmp = Path(work)
        app = tmp / "JustRite"
        stage(tmp, app)
        package(tmp, app)
