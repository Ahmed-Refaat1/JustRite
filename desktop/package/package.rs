//! Host-side packager for the desktop distributions.
mod portable;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    env,
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
const TARGET: &str = "x86_64-pc-windows-gnu";
type Assets = BTreeMap<String, (String, String)>;

fn run(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd
        .output()
        .with_context(|| format!("Could not run {cmd:?}"))?;
    ensure!(
        out.status.success(),
        "{cmd:?} failed\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(out.stdout)
}
fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
fn download(cache: &Path, sources: &Assets) -> Result<()> {
    fs::create_dir_all(cache)?;
    for (name, (url, expected)) in sources {
        let path = cache.join(name);
        if !path.is_file() {
            let tmp = tempfile::NamedTempFile::new_in(cache)?;
            run(Command::new("curl")
                .args(["--proto", "=https", "-fsSL", "--retry", "3", url, "-o"])
                .arg(tmp.path()))?;
            ensure!(
                digest(tmp.path())? == *expected,
                "Download checksum mismatch for {name}"
            );
            tmp.persist(&path)?;
        } else {
            ensure!(
                digest(&path)? == *expected,
                "Cached file checksum mismatch for {name}"
            );
        }
    }
    Ok(())
}
fn files(path: &Path) -> Result<Vec<PathBuf>> {
    let mut result = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    result.sort();
    Ok(result)
}
fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for from in files(src)? {
        let to = dest.join(from.file_name().unwrap());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}
fn unpack(path: &Path, to: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    for k in 0..archive.len() {
        let mut file = archive.by_index(k)?;
        if file.is_dir()
            || !(file.name().contains("/bin/") || file.name().contains("/share/poppler/"))
        {
            continue;
        }
        let path = to.join(file.enclosed_name().context("Unsafe archive path")?);
        fs::create_dir_all(path.parent().unwrap())?;
        io::copy(&mut file, &mut File::create(path)?)?;
    }
    Ok(())
}
/// Follow only the helper's local DLLs. System DLLs come from Windows.
fn programs(src: &Path, dest: &Path, programs: &[&str]) -> Result<()> {
    fs::create_dir_all(dest)?;
    let all: BTreeMap<_, _> = files(src)?
        .into_iter()
        .map(|path| {
            (
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_ascii_lowercase(),
                path,
            )
        })
        .collect();
    let mut pending = programs
        .iter()
        .map(|p| format!("{p}.exe"))
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    while let Some(key) = pending.pop() {
        if !seen.insert(key.clone()) || key.starts_with("api-ms-win-") || key == "ucrtbase.dll" {
            continue;
        }
        let Some(binary) = all.get(&key) else {
            ensure!(key.ends_with(".dll"), "Missing helper {key}");
            continue;
        };
        fs::copy(binary, dest.join(binary.file_name().unwrap()))?;
        let info = run(Command::new("x86_64-w64-mingw32-objdump")
            .arg("-p")
            .arg(binary))?;
        for line in String::from_utf8_lossy(&info).lines() {
            if let Some(name) = line.trim().strip_prefix("DLL Name:") {
                pending.push(name.trim().to_ascii_lowercase());
            }
        }
    }
    Ok(())
}
fn notices(cache: &Path, dest: &Path, assets: &Assets) -> Result<()> {
    fs::create_dir_all(dest)?;
    let mut out = File::create(dest.join("Sources.txt"))?;
    writeln!(
        out,
        "JustRite uses separate command-line programs for PDF processing and OCR.
See the bundled Poppler source archive, GPLv2 and data file notices.
Poppler Windows builds https://github.com/oschwartz10612/poppler-windows
Additional sources https://github.com/conda-forge/poppler-feedstock
Tesseract https://github.com/tesseract-ocr/tesseract/tree/5.5.6
qpdf https://github.com/qpdf/qpdf/tree/v12.4.4\n"
    )?;
    for (url, checksum) in assets.values() {
        writeln!(out, "{url}\n{checksum}\n")?;
    }
    for name in ["qpdf-license.txt", "poppler-src.tar.xz"] {
        fs::copy(cache.join(name), dest.join(name))?;
    }
    for name in ["Caveat-LICENSE.txt", "Inter-LICENSE.txt"] {
        fs::copy(Path::new("desktop/fonts").join(name), dest.join(name))?;
    }
    library_notices(dest, TARGET)
}
fn library_notices(dest: &Path, target: &str) -> Result<()> {
    let json = run(Command::new("cargo").args([
        "metadata",
        "--locked",
        "--offline",
        "--format-version",
        "1",
        "--filter-platform",
        target,
    ]))?;
    let meta: serde_json::Value = serde_json::from_slice(&json)?;
    let mut out = BufWriter::new(File::create(dest.join("Libraries.txt"))?);
    writeln!(
        out,
        "Rust dependency inventory, including build dependencies\n"
    )?;
    for p in meta["packages"]
        .as_array()
        .context("No package inventory")?
    {
        if p["source"].is_null() {
            continue;
        }
        let name = p["name"].as_str().unwrap_or_default();
        let root = Path::new(p["manifest_path"].as_str().unwrap())
            .parent()
            .unwrap();
        writeln!(
            out,
            "\n\n---- {name} {} {} ----\n",
            p["version"].as_str().unwrap_or_default(),
            p["license"].as_str().unwrap_or_default()
        )?;
        for entry in files(root)? {
            let lower = entry
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_lowercase();
            if entry.is_file()
                && ["license", "copying", "notice", "ofl"]
                    .iter()
                    .any(|prefix| lower.starts_with(prefix))
            {
                writeln!(out, "{}", String::from_utf8_lossy(&fs::read(entry)?))?;
            }
        }
        if name.starts_with("hayro-") {
            for file in [
                "assets/LICENSE.txt",
                "assets/LICENSE_FOXIT",
                "assets/CGATS_LICENSE.txt",
            ] {
                if root.join(file).is_file() {
                    writeln!(out, "{}", fs::read_to_string(root.join(file))?)?;
                }
            }
        }
        if name == "openssl-src" {
            writeln!(
                out,
                "{}",
                fs::read_to_string(root.join("openssl/LICENSE.txt"))?
            )?;
        }
    }
    out.flush()?;
    Ok(())
}
fn stage(tmp: &Path, app: &Path, cache: &Path, assets: &Assets) -> Result<()> {
    fs::create_dir(app)?;
    let target = PathBuf::from(env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()));
    let exe = app.join("JustRite.exe");
    fs::copy(target.join(TARGET).join("release/justrite.exe"), &exe)?;
    run(Command::new("x86_64-w64-mingw32-strip")
        .arg("--strip-debug")
        .arg(exe))?;
    fs::copy("desktop/Readme.txt", app.join("Readme.txt"))?;
    let licenses = app.join("licenses");
    notices(cache, &licenses, assets)?;
    for file in ["qpdf.zip", "poppler.zip"] {
        unpack(&cache.join(file), tmp)?;
    }
    let tools = app.join("tools");
    programs(
        &tmp.join("qpdf-12.4.4-mingw64/bin"),
        &tools.join("qpdf/bin"),
        &["qpdf"],
    )?;
    let pop = tmp.join("poppler-26.09.0");
    programs(
        &pop.join("Library/bin"),
        &tools.join("poppler/Library/bin"),
        &[
            "pdfinfo",
            "pdftotext",
            "pdfimages",
            "pdftoppm",
            "pdftohtml",
            "pdffonts",
        ],
    )?;
    copy_tree(
        &pop.join("share/poppler"),
        &tools.join("poppler/Library/share/poppler"),
    )?;
    fs::copy(
        pop.join("share/poppler/COPYING.gpl2"),
        licenses.join("Poppler-GPL2.txt"),
    )?;
    let ocr = tmp.join("ocr");
    run(
        Command::new(env::var_os("SEVENZIP").unwrap_or_else(|| "7z".into()))
            .args(["x", "-y"])
            .arg(format!("-o{}", ocr.display()))
            .arg(cache.join("tesseract.exe")),
    )?;
    let output = tools.join("tesseract");
    programs(&ocr, &output, &["tesseract"])?;
    copy_tree(&ocr.join("doc"), &licenses.join("Tesseract"))?;
    copy_tree(
        &ocr.join("tessdata/configs"),
        &output.join("tessdata/configs"),
    )?;
    fs::copy(
        ocr.join("tessdata/pdf.ttf"),
        output.join("tessdata/pdf.ttf"),
    )?;
    for file in ["eng.traineddata", "osd.traineddata"] {
        fs::copy(cache.join(file), output.join("tessdata").join(file))?;
    }
    Ok(())
}
fn collect(dir: &Path, result: &mut Vec<PathBuf>) -> Result<()> {
    for entry in files(dir)? {
        if entry.is_dir() {
            collect(&entry, result)?;
        }
        result.push(entry);
    }
    Ok(())
}
fn package(out: &Path, tmp: &Path, app: &Path) -> Result<()> {
    let portable = out.join("JustRite-Portable-x64.zip");
    let setup = out.join("JustRite-Setup-x64.exe");
    let mut zip = ZipWriter::new(BufWriter::new(File::create(&portable)?));
    let mut entries = vec![];
    collect(app, &mut entries)?;
    let manifest = tmp.join("remove.nsh");
    let mut nsis = File::create(&manifest)?;
    let mut total = 0;
    for file in entries {
        let relative = file
            .strip_prefix(app)?
            .to_str()
            .context("Invalid package filename")?;
        let op = if file.is_dir() {
            "RMDir"
        } else {
            total += file.metadata()?.len();
            zip.start_file(format!("JustRite/{relative}"), SimpleFileOptions::default())?;
            io::copy(&mut File::open(&file)?, &mut zip)?;
            "Delete"
        };
        writeln!(
            nsis,
            r#"{op} "$INSTDIR\{}""#,
            relative.replace('/', "\\").replace('$', "$$")
        )?;
    }
    zip.finish()?.flush()?;
    drop(nsis);
    println!(
        "Portable ZIP complete. Compressing {} MiB for setup.",
        total / 1048576
    );
    run(Command::new("makensis")
        .current_dir("desktop")
        .arg("-V2")
        .args([
            format!("-DSTAGE={}", app.display()),
            format!("-DOUTPUT={}", setup.display()),
            format!("-DSIZEKB={}", total / 1024),
            format!("-DREMOVE_LIST={}", manifest.display()),
        ])
        .arg("installer.nsi"))?;
    for file in [portable, setup] {
        println!("{}  {}", digest(&file)?, file.display());
    }
    Ok(())
}
fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    env::set_current_dir(root)?;
    if let Some(platform) = env::args().nth(1)
        && platform != "windows"
    {
        return portable::package(root, &platform);
    }
    let out = root.join("target/windows");
    fs::create_dir_all(&out)?;
    let cache = env::var_os("JUSTRITE_BUNDLES")
        .map(PathBuf::from)
        .unwrap_or_else(|| out.join("cache"));
    let assets = serde_json::from_str(include_str!("bundles.json"))?;
    download(&cache, &assets)?;
    let tmp = tempfile::tempdir_in(&out)?;
    let app = tmp.path().join("JustRite");
    stage(tmp.path(), &app, &cache, &assets)?;
    package(&out, tmp.path(), &app)
}
