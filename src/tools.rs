//! Request-scoped processing. Filenames, executable names and switches are
//! controlled by the desktop app. Input documents exist only in a per-job directory.
use crate::pdf;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;
use wait_timeout::ChildExt;
use zip::{ZipWriter, write::SimpleFileOptions};

const MAX_BYTES: usize = 256 * 1024 * 1024;
#[derive(Deserialize)]
pub struct Step {
    op: String,
    #[serde(default)]
    options: Value,
}
pub struct Output {
    stem: String,
    pub extension: String,
    pub bytes: Vec<u8>,
}
impl Output {
    pub fn name(&self) -> String {
        format!("{}.{}", self.stem, self.extension)
    }
    fn make(stem: &str, ext: &str, bytes: Vec<u8>) -> Result<Self> {
        ensure!(!bytes.is_empty(), "No output was generated.");
        ensure!(bytes.len() <= MAX_BYTES, "Output exceeds 256 MB.");
        Ok(Self {
            stem: safe(stem),
            extension: ext.into(),
            bytes,
        })
    }
}
fn safe(name: &str) -> String {
    let s: String = name
        .chars()
        .take(100)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.trim_matches('_').is_empty() {
        "JustRite".into()
    } else {
        s
    }
}

pub struct Job {
    root: TempDir,
    files: Vec<Output>,
    pub steps: Vec<Step>,
    pub batch: bool,
}
impl Job {
    pub fn new() -> Result<Self> {
        Ok(Self {
            root: tempfile::tempdir()?,
            files: vec![],
            steps: vec![],
            batch: false,
        })
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<()> {
        ensure!(self.files.len() < 256, "Maximum 256 input files.");
        let (stem, ext) = name.rsplit_once('.').unwrap_or(("file", "bin"));
        let ext = if data.starts_with(b"%PDF-") {
            "pdf".into()
        } else {
            safe(&ext.to_ascii_lowercase())
        };
        self.files.push(Output::make(stem, &ext, data.to_vec())?);
        Ok(())
    }
    pub fn run(self) -> Result<Output> {
        ensure!(!self.files.is_empty(), "Select a file first.");
        ensure!(
            (1..=16).contains(&self.steps.len()),
            "Choose between 1 and 16 steps."
        );
        let mut result = vec![];
        let mut size = 0;
        let batches = if self.batch {
            self.files.into_iter().map(|f| vec![f]).collect()
        } else {
            vec![self.files]
        };
        for (b, mut inputs) in batches.into_iter().enumerate() {
            for (i, step) in self.steps.iter().enumerate() {
                let dir = self.root.path().join(format!("job-{b}-{i}"));
                fs::create_dir(&dir)?;
                let out = step.execute(&dir, &inputs)?;
                inputs = vec![out];
                #[cfg(windows)]
                {
                    // An exiting console host can hold its working directory briefly.
                    // Keep cleanup strict but tolerate transient sharing violations.
                    let mut retries = 0;
                    loop {
                        match fs::remove_dir_all(&dir) {
                            Err(e) if e.raw_os_error() == Some(32) && retries < 8 => {
                                std::thread::sleep(Duration::from_millis(20 << retries.min(5)));
                                retries += 1;
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                            other => {
                                other.context("Removing temporary job files")?;
                                break;
                            }
                        }
                    }
                }
                #[cfg(not(windows))]
                fs::remove_dir_all(dir)?;
            }
            let out = inputs.remove(0);
            size += out.bytes.len();
            ensure!(size <= MAX_BYTES, "Batch exceeds 256 MB.");
            result.push(out);
        }
        if result.len() == 1 {
            return Ok(result.remove(0));
        }
        archive(
            "JustRite_batch",
            result
                .into_iter()
                .enumerate()
                .map(|(i, o)| (format!("{}-{}", i + 1, o.name()), o.bytes))
                .collect(),
        )
    }
}
fn archive(stem: &str, files: Vec<(String, Vec<u8>)>) -> Result<Output> {
    ensure!(!files.is_empty(), "No matching files found.");
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let mut total = 0;
    for (name, bytes) in files {
        total += bytes.len();
        ensure!(total <= MAX_BYTES, "Output exceeds 256 MB.");
        z.start_file(name, SimpleFileOptions::default())?;
        z.write_all(&bytes)?;
    }
    Output::make(stem, "zip", z.finish()?.into_inner())
}
fn items(dir: &Path, prefix: &str, ext: &str) -> Result<Vec<String>> {
    let mut list = vec![];
    let mut size = 0;
    for f in fs::read_dir(dir)? {
        let f = f?;
        let name = f.file_name().to_string_lossy().into_owned();
        if name.starts_with(prefix) && name.ends_with(ext) && f.file_type()?.is_file() {
            size += f.metadata()?.len();
            ensure!(
                size <= MAX_BYTES as u64 && list.len() < 1000,
                "Too many output files or pages."
            );
            list.push(name);
        }
    }
    list.sort();
    Ok(list)
}
fn bundle(dir: &Path, stem: &str, prefix: &str, ext: &str) -> Result<Output> {
    let mut files = vec![];
    for name in items(dir, prefix, ext)? {
        let data = fs::read(dir.join(&name))?;
        files.push((name, data));
    }
    archive(stem, files)
}
#[cfg(windows)]
pub(crate) fn executable(program: &str) -> Option<PathBuf> {
    use std::env;
    let root = env::current_exe().ok()?.parent()?.join("tools");
    let filename = format!("{program}.exe");
    let mut candidates = vec![
        root.join("qpdf/bin").join(&filename),
        root.join("poppler/Library/bin").join(&filename),
        root.join("tesseract").join(&filename),
    ];
    let prog = env::var_os("ProgramFiles").map(PathBuf::from);
    if let Some(dir) = prog {
        match program {
            "soffice" => candidates.push(dir.join("LibreOffice/program/soffice.exe")),
            "tesseract" => candidates.push(dir.join("Tesseract-OCR/tesseract.exe")),
            "pandoc" => candidates.push(dir.join("Pandoc/pandoc.exe")),
            "gs" => {
                if let Ok(entries) = fs::read_dir(dir.join("gs")) {
                    let mut versions: Vec<_> = entries.flatten().map(|e| e.path()).collect();
                    versions.sort();
                    candidates.extend(versions.iter().rev().map(|d| d.join("bin/gswin64c.exe")));
                }
            }
            _ => {}
        }
    }
    if let Some(user) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push(user.join("Pandoc").join(&filename));
        candidates.push(user.join("Programs/Tesseract-OCR").join(&filename));
    }
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path).filter(|d| d.is_absolute()) {
            if program == "gs" {
                candidates.push(dir.join("gswin64c.exe"));
            }
            candidates.push(dir.join(&filename));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}
#[cfg(windows)]
fn missing(program: &str) -> String {
    let app = match program {
        "gs" => "Ghostscript for Windows (64-bit)",
        "soffice" => "LibreOffice",
        "tesseract" => "Tesseract OCR",
        "pandoc" => "Pandoc",
        "pdfsig" => "Poppler with pdfsig.exe on PATH",
        other => other,
    };
    format!("This tool needs {app}. Install it on this PC, then reopen JustRite.")
}
#[cfg(unix)]
pub(crate) fn executable(program: &str) -> Option<PathBuf> {
    use std::{env, os::unix::fs::PermissionsExt};
    // Finder and desktop launchers often have a shorter PATH than a terminal.
    // Never load a helper from the document directory or a relative PATH entry.
    let path = env::var_os("PATH").unwrap_or_default();
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    dirs.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/opt/local/bin"),
        PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS"),
    ]);
    dirs.extend(env::split_paths(&path).filter(|p| p.is_absolute()));
    dirs.extend([
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ]);
    dirs.into_iter().map(|dir| dir.join(program)).find(|p| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}
#[cfg(unix)]
fn missing(program: &str) -> String {
    let package = match program {
        "soffice" => "LibreOffice",
        "gs" => "Ghostscript",
        "tesseract" => "Tesseract OCR",
        p if p.starts_with("pdf") => "Poppler utilities",
        other => other,
    };
    format!("This tool needs {package} ({program}). Install it and reopen JustRite.")
}
pub(crate) fn run(dir: &Path, program: &str, args: &[&str]) -> Result<String> {
    let exe = executable(program).with_context(|| missing(program))?;
    let mut command = Command::new(&exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        if program == "tesseract"
            && let Some(data) = exe
                .parent()
                .map(|p| p.join("tessdata"))
                .filter(|p| p.is_dir())
        {
            command.env("TESSDATA_PREFIX", data);
        }
    }
    let stdout = dir.join("stdout.log");
    let stderr = dir.join("stderr.log");
    let mut child = command
        .current_dir(dir)
        .env_remove("JUSTRITE_PASSWORD")
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&stdout)?)
        .stderr(fs::File::create(&stderr)?)
        .spawn()
        .with_context(|| missing(program))?;
    let Some(status) = child.wait_timeout(Duration::from_secs(100))? else {
        let _ = child.kill();
        let _ = child.wait();
        bail!("Processing took too long. Try a smaller file.");
    };
    let log = fs::read_to_string(stdout).unwrap_or_default();
    if !status.success() && !(program == "qpdf" && status.code() == Some(3)) {
        let error = fs::read_to_string(stderr).unwrap_or_default();
        let msg = if error.trim().is_empty() {
            &log
        } else {
            &error
        };
        bail!(
            "{program}: {}",
            msg.lines()
                .take(4)
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(360)
                .collect::<String>()
        );
    }
    Ok(log)
}
fn page_selection(s: &str, count: u32) -> Result<Vec<u32>> {
    let mut result = vec![];
    let n = |raw: &str| -> Result<u32> {
        let v = if raw.trim() == "z" {
            count
        } else {
            raw.trim()
                .parse()
                .context("Use page numbers, for example 1-3, 5.")?
        };
        ensure!(
            v > 0 && v <= count,
            "Page {v} is outside the document (1–{count})."
        );
        Ok(v)
    };
    for part in s.split(',') {
        let p = part.trim();
        if p == "odd" || p == "even" {
            result.extend((1..=count).filter(|v| v % 2 == u32::from(p == "odd")));
        } else if let Some((start, end)) = p.split_once('-') {
            let (a, b) = (n(start)?, n(end)?);
            if a <= b {
                result.extend(a..=b)
            } else {
                result.extend((b..=a).rev())
            }
        } else {
            result.push(n(p)?);
        }
        ensure!(result.len() <= 5000, "Too many pages selected.");
    }
    ensure!(!result.is_empty(), "Select at least one page.");
    Ok(result)
}
fn join(nums: &[u32]) -> String {
    nums.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}
fn qpages(dir: &Path, src: &str, nums: &[u32], dest: &str) -> Result<()> {
    ensure!(!nums.is_empty(), "Keep at least one page.");
    run(dir, "qpdf", &[src, "--pages", ".", &join(nums), "--", dest])?;
    Ok(())
}
fn combine(dir: &Path, files: &[String], dest: &str) -> Result<()> {
    let mut args = vec!["--empty", "--pages"];
    args.extend(files.iter().map(String::as_str));
    args.extend(["--", dest]);
    run(dir, "qpdf", &args)?;
    Ok(())
}
fn render(dir: &Path, src: &str, dpi: u32, fmt: &str) -> Result<Vec<String>> {
    run(
        dir,
        "pdftoppm",
        &[
            "-scale-to",
            &dpi.to_string(),
            if fmt == "jpg" { "-jpeg" } else { "-png" },
            src,
            "page",
        ],
    )?;
    items(dir, "page-", fmt)
}
fn obtain(dir: &Path, file: &str, stem: &str) -> Result<Output> {
    let path = dir.join(file);
    ensure!(
        path.is_file(),
        "The converter produced no file. Check the input format."
    );
    ensure!(
        fs::metadata(&path)?.len() <= MAX_BYTES as u64,
        "Output exceeds 256 MB."
    );
    Output::make(
        stem,
        file.rsplit('.').next().unwrap_or("pdf"),
        fs::read(path)?,
    )
}
impl Step {
    fn execute(&self, dir: &Path, inputs: &[Output]) -> Result<Output> {
        let op = self.op.as_str();
        let opt = &self.options;
        let first = &inputs[0];
        let stem = format!("{}_{}", first.stem, op);
        let string = |k: &str| opt[k].as_str().unwrap_or_default();
        let num = |k: &str, d: u32| {
            opt[k]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(d)
        };
        if op == "certSign" {
            ensure!(
                inputs.len() == 2 && first.extension == "pdf",
                "Choose the PDF first, then a .p12 or .pfx certificate."
            );
            let signed = crate::signature::sign(
                &first.bytes,
                &inputs[1].bytes,
                string("password"),
                string("reason"),
            )?;
            return Output::make(&stem, "pdf", signed);
        }
        let mut paths = vec![];
        for (i, f) in inputs.iter().enumerate() {
            let name = format!("input-{i}.{}", f.extension);
            fs::write(dir.join(&name), &f.bytes)?;
            paths.push(name);
        }
        let src = paths[0].as_str();
        let input = dir.join(src);
        let dest = "out.pdf";
        let out = |bytes| Output::make(&stem, "pdf", bytes);
        let count = || -> Result<u32> {
            let n = run(dir, "qpdf", &["--show-npages", src])?.trim().parse()?;
            ensure!(
                (1..=5000).contains(&n),
                "Select a document with 1 to 5000 pages."
            );
            Ok(n)
        };
        if !matches!(op, "images" | "office" | "markdown") {
            ensure!(first.extension == "pdf", "This step requires a PDF.");
        }
        match op {
            "merge" => {
                ensure!(paths.len() >= 2, "Choose at least two PDFs.");
                combine(dir, &paths, dest)?;
            }
            "chapters" => {
                let toc = pdf::load(&input)?
                    .get_toc()
                    .context("This PDF has no readable bookmarks.")?;
                let total = count()?;
                let mut starts = vec![1];
                starts.extend(
                    toc.toc
                        .iter()
                        .filter(|t| t.level == 1)
                        .map(|t| t.page as u32)
                        .filter(|p| *p <= total && *p > 1),
                );
                starts.sort_unstable();
                starts.dedup();
                starts.push(total + 1);
                ensure!(
                    (3..=501).contains(&starts.len()),
                    "Expected 2 to 500 chapters at the top bookmark level."
                );
                for (i, pair) in starts.windows(2).enumerate() {
                    qpages(
                        dir,
                        src,
                        &(pair[0]..pair[1]).collect::<Vec<_>>(),
                        &format!("chapter-{:03}.pdf", i + 1),
                    )?;
                }
                return bundle(dir, &stem, "chapter-", "pdf");
            }
            "splitSize" => {
                let limit = num("kb", 1024).clamp(1, 262144) as u64 * 1024;
                let total = count()?;
                ensure!(total <= 500, "Split by size supports up to 500 pages.");
                let mut ranges = vec![(1, total)];
                while let Some((a, b)) = ranges.pop() {
                    let name = format!("part-{a:04}.pdf");
                    qpages(dir, src, &(a..=b).collect::<Vec<_>>(), &name)?;
                    let path = dir.join(name);
                    if fs::metadata(&path)?.len() > limit {
                        ensure!(
                            a < b,
                            "Page {a} alone exceeds the size limit. Compress the PDF first."
                        );
                        fs::remove_file(path)?;
                        let mid = (a + b) / 2;
                        ranges.extend([(a, mid), (mid + 1, b)]);
                    }
                }
                return bundle(dir, &stem, "part-", "pdf");
            }
            "split" => {
                let n = num("count", 1).clamp(1, 5000);
                run(
                    dir,
                    "qpdf",
                    &[src, &format!("--split-pages={n}"), "part-%d.pdf"],
                )?;
                return bundle(dir, &stem, "part-", "pdf");
            }
            "extract" | "remove" | "reorder" | "reverse" => {
                let n = count()?;
                let mut nums = page_selection(
                    if op == "reverse" {
                        "z-1"
                    } else {
                        string("pages")
                    },
                    n,
                )?;
                if op == "remove" {
                    nums = (1..=n).filter(|i| !nums.contains(i)).collect();
                }
                qpages(dir, src, &nums, dest)?;
            }
            "rotate" => {
                let angle = num("angle", 90);
                ensure!([90, 180, 270].contains(&angle), "Invalid rotation");
                let range = if string("pages").is_empty() {
                    "1-z".into()
                } else {
                    join(&page_selection(string("pages"), count()?)?)
                };
                run(
                    dir,
                    "qpdf",
                    &[src, &format!("--rotate=+{angle}:{range}"), dest],
                )?;
            }
            "organize" => {
                let order = opt["order"].as_array().context("Page order is missing")?;
                let nums = page_selection(
                    &order
                        .iter()
                        .map(|v| v["page"].to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                    count()?,
                )?;
                qpages(dir, src, &nums, "sorted.pdf")?;
                let mut args = vec!["sorted.pdf".to_string()];
                for deg in [90, 180, 270] {
                    let selected = order
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v["rotate"].as_i64() == Some(deg))
                        .map(|(i, _)| i as u32 + 1)
                        .collect::<Vec<_>>();
                    if !selected.is_empty() {
                        args.push(format!("--rotate=+{deg}:{}", join(&selected)))
                    }
                }
                args.push(dest.into());
                run(
                    dir,
                    "qpdf",
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                )?;
            }
            "overlay" => {
                ensure!(paths.len() == 2, "Select the base and overlay PDFs.");
                run(
                    dir,
                    "qpdf",
                    &[src, "--overlay", &paths[1], "--repeat=1-z", "--", dest],
                )?;
            }
            "compress" | "repair" if executable("gs").is_none() => {
                let quality = match string("quality") {
                    "low" => "--jpeg-quality=40",
                    "high" => "--jpeg-quality=93",
                    _ => "--jpeg-quality=75",
                };
                let mut args = vec![src];
                if op == "compress" {
                    args.extend([
                        "--object-streams=generate",
                        "--recompress-flate",
                        "--compression-level=9",
                        "--optimize-images",
                        quality,
                    ]);
                }
                args.push(dest);
                run(dir, "qpdf", &args)?;
            }
            "compress" | "gray" | "repair" | "archive" => {
                let preset = match string("quality") {
                    "low" => "/screen",
                    "high" => "/printer",
                    _ => "/ebook",
                };
                let mut args = vec![
                    "-dSAFER",
                    "-dBATCH",
                    "-dNOPAUSE",
                    "-sDEVICE=pdfwrite",
                    "-dDetectDuplicateImages=true",
                    "-sOutputFile=out.pdf",
                ];
                let setting = format!("-dPDFSETTINGS={preset}");
                match op {
                    "compress" => args.push(&setting),
                    "gray" => args.push("-sColorConversionStrategy=Gray"),
                    "archive" => args.extend([
                        "-dPDFA=2",
                        "-dPDFACompatibilityPolicy=1",
                        "-sColorConversionStrategy=RGB",
                        "-dEmbedAllFonts=true",
                    ]),
                    _ => {}
                }
                args.push(src);
                run(dir, "gs", &args)?;
            }
            "flatten" | "decompress" | "optimize" | "linearize" => {
                let switches = match op {
                    "flatten" => vec!["--generate-appearances", "--flatten-annotations=all"],
                    "decompress" => vec!["--stream-data=uncompress", "--object-streams=disable"],
                    "linearize" => vec!["--linearize"],
                    _ => vec![
                        "--object-streams=generate",
                        "--recompress-flate",
                        "--compression-level=9",
                    ],
                };
                let mut args = vec![src];
                args.extend(switches);
                args.push(dest);
                run(dir, "qpdf", &args)?;
            }
            "protect" | "permissions" => {
                let pwd = string("password");
                ensure!(
                    !pwd.is_empty() && !pwd.starts_with('@'),
                    "Enter a password that does not start with @."
                );
                let owner = uuid::Uuid::new_v4().to_string();
                let mut args = vec![src, "--encrypt", pwd, &owner, "256"];
                if op == "permissions" {
                    args = vec![
                        src,
                        "--encrypt",
                        "",
                        pwd,
                        "256",
                        "--modify=none",
                        "--extract=n",
                    ];
                    if string("print") == "no" {
                        args.push("--print=none")
                    }
                }
                args.extend(["--", dest]);
                run(dir, "qpdf", &args)?;
            }
            "unlock" => {
                run(
                    dir,
                    "qpdf",
                    &[
                        src,
                        &format!("--password={}", string("password")),
                        "--decrypt",
                        dest,
                    ],
                )?;
            }
            "attachments" | "portfolio" => {
                ensure!(paths.len() > 1, "Add at least one attachment.");
                let mut args = vec![src.to_string()];
                for (i, f) in paths.iter().enumerate().skip(1) {
                    args.extend([
                        "--add-attachment".to_string(),
                        f.clone(),
                        format!("--filename={}", inputs[i].name()),
                        format!("--key={i}-{}", inputs[i].name()),
                        "--".into(),
                    ]);
                }
                args.push(dest.into());
                run(
                    dir,
                    "qpdf",
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                )?;
                if op == "portfolio" {
                    return out(pdf::edit(&dir.join(dest), op, opt, &[])?);
                }
            }
            "images" => {
                return out(pdf::images(
                    &inputs.iter().map(|i| i.bytes.clone()).collect::<Vec<_>>(),
                    string("size"),
                    &opt["dimensions"],
                )?);
            }
            "jpg" | "png" => {
                let files = render(dir, src, num("pixels", 1800).clamp(500, 3600), op)?;
                if files.len() == 1 {
                    return obtain(dir, &files[0], &stem);
                }
                return bundle(dir, &stem, "page-", op);
            }
            "extractImages" => {
                run(dir, "pdfimages", &["-all", src, "image"])?;
                return bundle(dir, &stem, "image-", "");
            }
            "text" | "csv" | "rename" => {
                run(dir, "pdftotext", &["-layout", src, "content.txt"])?;
                let text = fs::read_to_string(dir.join("content.txt"))?;
                ensure!(
                    !text.trim().is_empty(),
                    "No text found. Run OCR first for a scan."
                );
                if op == "rename" {
                    return Output::make(
                        text.trim().lines().next().unwrap_or("Document"),
                        "pdf",
                        first.bytes.clone(),
                    );
                }
                if op == "csv" {
                    let mut rows = String::new();
                    for line in text.lines().filter(|s| !s.trim().is_empty()) {
                        let cells = line
                            .split("  ")
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| {
                                let guard = if s.starts_with(['=', '-', '+', '@']) {
                                    "'"
                                } else {
                                    ""
                                };
                                format!("\"{guard}{}\"", s.replace('"', "\"\""))
                            })
                            .collect::<Vec<_>>();
                        rows += &cells.join(",");
                        rows.push('\n');
                    }
                    return Output::make(&stem, "csv", rows.into_bytes());
                }
                return Output::make(&stem, "txt", text.into_bytes());
            }
            "pptx" => {
                let pictures = render(dir, src, 1800, "png")?;
                let slides = pictures
                    .iter()
                    .map(|p| format!("![]({p})"))
                    .collect::<Vec<_>>()
                    .join("\n\n---\n\n");
                fs::write(dir.join("slides.md"), slides)?;
                run(
                    dir,
                    "pandoc",
                    &["slides.md", "-t", "pptx", "-o", "slides.pptx"],
                )?;
                return obtain(dir, "slides.pptx", &stem);
            }
            "office" | "docx" | "markdown" => {
                let dest_ext = match op {
                    "docx" => "docx",
                    _ => "pdf",
                };
                let mut source = src;
                if op == "office" {
                    ensure!(
                        matches!(
                            first.extension.as_str(),
                            "docx"
                                | "doc"
                                | "odt"
                                | "ppt"
                                | "pptx"
                                | "odp"
                                | "xls"
                                | "xlsx"
                                | "ods"
                                | "txt"
                                | "rtf"
                                | "csv"
                        ),
                        "Choose a supported Office document."
                    )
                }
                if op == "markdown" {
                    run(
                        dir,
                        "pandoc",
                        &[
                            "--sandbox",
                            "--standalone",
                            "--from=markdown-raw_html-raw_tex",
                            src,
                            "-o",
                            "source.rtf",
                        ],
                    )?;
                    source = "source.rtf";
                }
                let profile = format!(
                    "-env:UserInstallation={}",
                    url::Url::from_directory_path(dir.join("profile"))
                        .map_err(|_| anyhow::anyhow!("Invalid temporary profile path"))?
                );
                let mut args = vec!["--headless", "--norestore", &profile];
                if op == "docx" {
                    args.push("--infilter=writer_pdf_import");
                }
                args.extend(["--convert-to", dest_ext, "--outdir", ".", source]);
                run(dir, "soffice", &args)?;
                let base = source.split('.').next().unwrap_or("source");
                return obtain(dir, &format!("{base}.{dest_ext}"), &stem);
            }
            "html" => {
                run(
                    dir,
                    "pdftohtml",
                    &["-s", "-noframes", "-hidden", "-c", src, "export.html"],
                )?;
                return bundle(dir, &stem, "export", "");
            }
            "accessibility" => {
                let d = pdf::load(&input)?;
                let root = d.catalog()?;
                let title = d
                    .trailer
                    .get(b"Info")
                    .and_then(|v| d.dereference(v))
                    .and_then(|(_, v)| v.as_dict())
                    .is_ok_and(|dict| dict.has(b"Title"));
                let mut summary = String::from("JustRite accessibility checks\n\n");
                for (label, present) in [
                    ("Document title", title),
                    ("Document language", root.has(b"Lang")),
                    ("Structure tree", root.has(b"StructTreeRoot")),
                    ("Bookmarks", root.has(b"Outlines")),
                    ("Mark information", root.has(b"MarkInfo")),
                ] {
                    summary.push_str(&format!(
                        "{label}: {}\n",
                        if present { "present" } else { "missing" }
                    ));
                }
                let figures = d
                    .objects
                    .values()
                    .filter_map(|o| o.as_dict().ok())
                    .filter(|v| {
                        v.get(b"S").and_then(lopdf::Object::as_name).ok() == Some(b"Figure")
                    })
                    .collect::<Vec<_>>();
                summary.push_str(&format!("Tagged figures: {}. Missing alternate text: {}.\n\nReview reading order, contrast, captions and untagged images manually. This report does not certify PDF/UA compliance.",figures.len(),figures.iter().filter(|f|!f.has(b"Alt")).count()));
                return Output::make(&stem, "txt", summary.into_bytes());
            }
            "info" | "fonts" | "scripts" | "signatures" | "structure" | "check" => {
                let data = match op {
                    "fonts" => run(dir, "pdffonts", &[src])?,
                    "scripts" => run(dir, "pdfinfo", &["-js", src])?,
                    "signatures" => run(dir, "pdfsig", &[src]).unwrap_or_else(|e| e.to_string()),
                    "structure" => run(dir, "pdfinfo", &["-struct", src])?,
                    "check" => run(dir, "qpdf", &["--check", src])?,
                    _ => run(dir, "pdfinfo", &["-box", src])?,
                };
                let data = if data.trim().is_empty() {
                    "No entries found.".into()
                } else {
                    data
                };
                return Output::make(&stem, "txt", data.into_bytes());
            }
            "compare" => {
                ensure!(paths.len() == 2, "Choose two PDFs to compare.");
                for (n, f) in paths.iter().enumerate() {
                    run(dir, "pdftotext", &["-layout", f, &format!("{n}.txt")])?;
                }
                let a = fs::read_to_string(dir.join("0.txt"))?;
                let b = fs::read_to_string(dir.join("1.txt"))?;
                ensure!(
                    !a.trim().is_empty() || !b.trim().is_empty(),
                    "No text to compare. Run OCR first."
                );
                let diff = similar::TextDiff::from_lines(&a, &b)
                    .unified_diff()
                    .header(&first.name(), &inputs[1].name())
                    .to_string();
                return Output::make(
                    &stem,
                    "txt",
                    if diff.is_empty() {
                        b"No text differences found.".to_vec()
                    } else {
                        diff.into_bytes()
                    },
                );
            }
            "ocr" | "autoRotate" | "removeBlanks" | "invert" | "contrast" | "threshold"
            | "raster" | "scan" | "replaceColor" | "tiles" => {
                let pics = render(
                    dir,
                    src,
                    if op == "removeBlanks" { 600 } else { 2200 },
                    "png",
                )?;
                let mut docs = vec![];
                let mut selected = vec![];
                let mut processed = vec![];
                let mut rotate = vec![];
                for (i, f) in pics.iter().enumerate() {
                    let p = i + 1;
                    if op == "ocr" {
                        let name = format!("searchable{p}");
                        let lang = if string("language").is_empty() {
                            "eng"
                        } else {
                            string("language")
                        };
                        ensure!(
                            lang.chars()
                                .all(|c| c.is_ascii_alphabetic() || c == '+' || c == '_'),
                            "Invalid OCR language"
                        );
                        run(
                            dir,
                            "tesseract",
                            &[f, &name, "-l", lang, "--dpi", "200", "pdf"],
                        )?;
                        docs.push(format!("{name}.pdf"));
                        continue;
                    }
                    if op == "autoRotate" {
                        let s =
                            run(dir, "tesseract", &[f, "stdout", "--psm", "0"]).unwrap_or_default();
                        if let Some(deg) = s
                            .lines()
                            .find_map(|l| l.strip_prefix("Rotate: "))
                            .filter(|v| matches!(*v, "90" | "180" | "270"))
                        {
                            rotate.push(format!("--rotate=+{deg}:{p}"))
                        }
                        continue;
                    }
                    let mut im = image::open(dir.join(f))?;
                    match op {
                        "removeBlanks" => {
                            let b = im.to_luma8();
                            if b.as_raw().iter().filter(|v| **v < 230).count() > b.len() / 2000 {
                                selected.push(p as u32);
                            }
                            continue;
                        }
                        "replaceColor" => {
                            let parse = |key: &str| -> Result<[u8; 3]> {
                                let raw = string(key).trim_start_matches('#');
                                ensure!(
                                    raw.len() == 6 && raw.is_ascii(),
                                    "Use a six-digit RGB color."
                                );
                                Ok([
                                    u8::from_str_radix(&raw[..2], 16)?,
                                    u8::from_str_radix(&raw[2..4], 16)?,
                                    u8::from_str_radix(&raw[4..], 16)?,
                                ])
                            };
                            let from = parse("from")?;
                            let to = parse("to")?;
                            let tolerance = num("tolerance", 12).min(255) as u8;
                            let mut rgb = im.into_rgb8();
                            for pixel in rgb.pixels_mut() {
                                if (0..3).all(|i| pixel[i].abs_diff(from[i]) <= tolerance) {
                                    pixel.0 = to;
                                }
                            }
                            im = rgb.into();
                        }
                        "tiles" => {
                            let cols = num("columns", 2).clamp(1, 10);
                            let rows = num("rows", 1).clamp(1, 10);
                            ensure!(
                                processed.len() + (rows * cols) as usize <= 1000,
                                "Too many output pages"
                            );
                            for row in 0..rows {
                                for col in 0..cols {
                                    let (x, y) =
                                        (col * im.width() / cols, row * im.height() / rows);
                                    let tile = im.crop_imm(
                                        x,
                                        y,
                                        (col + 1) * im.width() / cols - x,
                                        (row + 1) * im.height() / rows - y,
                                    );
                                    let mut bytes = Cursor::new(Vec::new());
                                    tile.write_to(&mut bytes, image::ImageFormat::Jpeg)?;
                                    processed.push(bytes.into_inner());
                                }
                            }
                            continue;
                        }
                        "invert" => im.invert(),
                        "contrast" => im = im.adjust_contrast(num("contrast", 25).min(90) as f32),
                        "threshold" => {
                            let mut b = im.to_luma8();
                            for pixel in b.as_mut() {
                                *pixel = if *pixel > num("level", 160).min(255) as u8 {
                                    255
                                } else {
                                    0
                                }
                            }
                            im = b.into();
                        }
                        "scan" => im = im.grayscale().blur(0.8).adjust_contrast(14.),
                        _ => {}
                    }
                    let mut data = Cursor::new(Vec::new());
                    im.write_to(&mut data, image::ImageFormat::Jpeg)?;
                    processed.push(data.into_inner());
                }
                match op {
                    "ocr" => combine(dir, &docs, dest)?,
                    "autoRotate" => {
                        let mut args = vec![src];
                        args.extend(rotate.iter().map(String::as_str));
                        args.push(dest);
                        run(dir, "qpdf", &args)?;
                    }
                    "removeBlanks" => qpages(dir, src, &selected, dest)?,
                    _ => return out(pdf::images(&processed, "", &Value::Null)?),
                }
            }
            "annotate" => {
                return out(pdf::edit(
                    &input,
                    op,
                    opt,
                    &inputs[1..]
                        .iter()
                        .map(|f| f.bytes.clone())
                        .collect::<Vec<_>>(),
                )?);
            }
            _ => return out(pdf::edit(&input, op, opt, &[])?),
        }
        obtain(dir, dest, &stem)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selections() {
        assert_eq!(page_selection("3-1, 2, z", 4).unwrap(), [3, 2, 1, 2, 4]);
        assert_eq!(page_selection("even", 5).unwrap(), [2, 4]);
        for invalid in ["", "0", "2-6", "--empty", "-1", "1;2"] {
            assert!(page_selection(invalid, 5).is_err());
        }
    }
    #[test]
    fn sample_round_trip() {
        let bytes = pdf::sample("Quarterly report.pdf").unwrap();
        let mut job = Job::new().unwrap();
        job.add("../../input.pdf", &bytes).unwrap();
        job.steps = serde_json::from_str(
            r#"[{"op":"watermark","options":{"text":"Q3"}},{"op":"layout","options":{"count":2}}]"#,
        )
        .unwrap();
        let out = job.run().unwrap();
        assert!(!out.name().contains('/'));
        assert_eq!(
            lopdf::Document::load_mem(&out.bytes)
                .unwrap()
                .get_pages()
                .len(),
            2
        );
    }
}
