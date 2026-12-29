use super::content::{self, Changes, Edits, Run};
use super::{
    drawing::{self, INK, Item, Renderer},
    slides::Deck,
};
use crate::{pdf, tools};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use egui::{Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufReader, BufWriter, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub pages: Vec<Vec<Item>>,
    pub kind: String,
    pub sizes: Vec<[f32; 2]>,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub comments: Vec<String>,
    #[serde(default)]
    pub order: Vec<usize>,
    #[serde(default)]
    pub edits: Edits,
}
pub struct File {
    pub project: Project,
    pub dir: PathBuf,
    pub deck: Option<Deck>,
    persisted: bool,
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
pub fn earlier_projects(root: &Path) -> Vec<(String, PathBuf)> {
    let mut all = vec![];
    // The previous Windows release kept an index and revision files. Open them
    // as new drafts so that the original workspace is untouched.
    if let Some(old) = root.parent().map(|p| p.join("Workspace"))
        && let Ok(bytes) = fs::read(old.join("index.json"))
        && let Ok(Value::Object(o)) = serde_json::from_slice(&bytes)
    {
        for (id, e) in o {
            if e["trashed"] == true || Uuid::parse_str(&id).is_err() {
                continue;
            }
            let kind = if e["kind"] == "pdf" { "pdf" } else { "board" };
            let f = old.join(format!(
                "{}-{}.{}",
                id,
                e["rev"].as_u64().unwrap_or(1),
                kind
            ));
            if let Ok(time) = f.metadata().and_then(|m| m.modified()) {
                all.push((time, e["name"].as_str().unwrap_or("Imported").into(), f));
            }
        }
    }
    all.sort_by_key(|i| std::cmp::Reverse(i.0));
    all.into_iter().map(|(_, n, p)| (n, p)).collect()
}
pub fn import_scene(v: &Value) -> Result<Vec<Item>> {
    let mut out = vec![];
    let num = |v: &Value| v.as_f64().unwrap_or_default() as f32;
    let color = |v: &Value| {
        v.as_str()
            .and_then(|s| u32::from_str_radix(s.strip_prefix('#')?, 16).ok())
            .unwrap_or_default()
    };
    if let Some(name) = v["template"].as_str()
        && !v["elements"].is_array()
    {
        ensure!(
            matches!(name, "brainstorm" | "wireframe" | "kanban" | "retro"),
            "Unknown template"
        );
        return Ok(drawing::template(name));
    }
    for e in v["elements"]
        .as_array()
        .context("This board is missing elements")?
    {
        if e["isDeleted"] == true {
            continue;
        }
        let kind = match e["type"].as_str().unwrap_or("") {
            "rectangle" => "Rectangle",
            "diamond" => "Decision",
            "ellipse" => "Ellipse",
            "line" => "Line",
            "arrow" => "Arrow",
            "freedraw" => "Pencil",
            "text" => "Text",
            "image" => "Image",
            "frame" => "Frame",
            _ => continue,
        };
        let p = pos2(num(&e["x"]), num(&e["y"]));
        let mut i = Item::new(
            out.len() as u64 + 1,
            kind,
            p,
            p + vec2(num(&e["width"]), num(&e["height"])),
            color(&e["strokeColor"]),
        );
        if i.color == 0 || i.color == 0x1e1e1e {
            i.color = INK
        }
        i.width = num(&e["strokeWidth"]).max(1.);
        i.fill = color(&e["backgroundColor"]);
        i.label = e["text"].as_str().unwrap_or("").into();
        if let Some(points) = e["points"].as_array() {
            for pt in points {
                let xy = p + vec2(num(&pt[0]), num(&pt[1]));
                if i.free() { i.append(xy, 0.) } else { i.b = xy }
            }
        }
        if kind == "Image"
            && let Some(data) = e["fileId"]
                .as_str()
                .and_then(|k| v["files"][k]["dataURL"].as_str())
                .and_then(|s| s.split_once(','))
                .map(|p| p.1)
        {
            let mut png = Cursor::new(vec![]);
            image::load_from_memory(&STANDARD.decode(data)?)?
                .write_to(&mut png, image::ImageFormat::Png)?;
            i.image = STANDARD.encode(png.into_inner()).into()
        }
        out.push(i)
    }
    Ok(out)
}
impl File {
    pub fn blank(root: &Path, demo: bool) -> Self {
        Self {
            project: Project {
                title: if demo {
                    "Service architecture"
                } else {
                    "Untitled board"
                }
                .into(),
                kind: "board".into(),
                page: 0,
                pages: vec![if demo { drawing::sample() } else { vec![] }],
                sizes: vec![[1100., 700.]],
                comments: vec![],
                order: vec![],
                edits: Edits::new(),
            },
            dir: root.join(Uuid::new_v4().to_string()),
            deck: None,
            persisted: false,
        }
    }
    pub fn source(&self) -> PathBuf {
        self.dir.join(format!("original.{}", self.project.kind))
    }
    pub fn open(root: &Path, path: &Path) -> Result<Self> {
        let kind = ext(path);
        let mut file = Self::blank(root, false);
        let meta = path.metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= 256 * 1024 * 1024,
            "Choose a file up to 256 MB"
        );
        let mut signature = [0; 2];
        let archive = kind == "justrite"
            && fs::File::open(path)?.read_exact(&mut signature).is_ok()
            && signature == *b"PK";
        file.project.title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut original = None;
        match kind.as_str() {
            "pdf" | "pptx" => {
                file.project.kind = kind.clone();
                let sizes = if kind == "pdf" {
                    pdf_sizes(path)?
                } else {
                    let deck = Deck::open(path)?;
                    vec![deck.size(); deck.slides.len()]
                };
                file.project.pages = vec![vec![]; sizes.len()];
                file.project.sizes = sizes;
            }
            "json"
                if path.file_name().is_some_and(|s| s == "project.json")
                    && path.parent().and_then(Path::parent) == Some(root) =>
            {
                file.dir = path.parent().unwrap().to_path_buf();
                file.persisted = true;
                file.project = serde_json::from_reader(BufReader::new(fs::File::open(path)?))?;
            }
            "justrite" if archive => {
                const LIMIT: u64 = 256 * 1024 * 1024;
                let mut zip = zip::ZipArchive::new(BufReader::new(fs::File::open(path)?))?;
                let metadata = zip.by_name("project.json")?;
                ensure!(metadata.size() <= LIMIT, "Project exceeds 256 MB");
                file.project = serde_json::from_reader(BufReader::new(metadata.take(LIMIT)))?;
                if file.project.kind != "board" {
                    let mut temp = tempfile::NamedTempFile::new_in(root)?;
                    let mut src = zip.by_name("original")?.take(LIMIT + 1);
                    let count = std::io::copy(&mut src, &mut temp)?;
                    ensure!(count <= LIMIT, "The embedded document exceeds 256 MB");
                    original = Some(temp);
                }
            }
            "justrite" | "excalidraw" | "board" => {
                let value: Value = serde_json::from_reader(BufReader::new(fs::File::open(path)?))?;
                if value["pages"].is_array() {
                    file.project = serde_json::from_value(value)?;
                    ensure!(file.board(), "Missing the original document")
                } else {
                    file.project.pages[0] = import_scene(&value)?;
                }
            }
            _ => bail!("Open a PDF, PPTX, JustRite or Excalidraw file."),
        }
        let p = &file.project;
        p.validate_edits()?;
        ensure!(
            matches!(p.kind.as_str(), "board" | "pdf" | "pptx")
                && p.pages.len() == p.sizes.len()
                && p.page < p.pages.len()
                && p.sizes.iter().flatten().all(|v| *v >= 1. && *v < 20000.),
            "Invalid page data"
        );
        fs::create_dir_all(&file.dir)?;
        if matches!(kind.as_str(), "pdf" | "pptx") {
            fs::copy(path, file.source())?;
        } else if let Some(temp) = original {
            temp.persist(file.source())?;
        }

        if p.kind == "pptx" && file.deck.is_none() {
            file.deck = Some(Deck::open(&file.source())?);
        }
        if let Some(deck) = &file.deck {
            ensure!(deck.slides.len() == p.pages.len(), "Slide count changed");
        }
        if p.kind == "pdf" && kind != "pdf" {
            ensure!(
                pdf_sizes(&file.source())?.len() == p.pages.len(),
                "PDF page count changed"
            );
        }
        if kind != "json" {
            file.save()?;
        }
        Ok(file)
    }
    pub fn board(&self) -> bool {
        self.project.kind == "board"
    }
    pub fn save(&mut self) -> Result<()> {
        // A second window may have moved this project to Trash.
        if self.persisted {
            ensure!(
                self.dir.join("project.json").is_file(),
                "Project moved or deleted. Use Save as to keep this copy."
            );
        } else {
            fs::create_dir_all(&self.dir)?;
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&self.dir)?;
        {
            let mut output = BufWriter::new(&mut tmp);
            serde_json::to_writer(&mut output, &self.project)?;
            output.flush()?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist(self.dir.join("project.json"))?;
        self.persisted = true;
        atomic(&self.dir.join("title.txt"), self.project.title.as_bytes())
    }
    pub fn area(&self, i: usize) -> Rect {
        if self.board() {
            drawing::bounds(&self.project.pages[i])
        } else {
            Rect::from_min_size(Pos2::ZERO, self.project.sizes[i].into())
        }
    }
    pub fn text_runs(&mut self) -> Result<Vec<Run>> {
        let src = self.project.source_index(self.project.page);
        if let Some(deck) = self.deck.as_mut() {
            return deck.text(src);
        }
        let mut doc = pdf::load(&self.source())?;
        let id = *doc
            .get_pages()
            .get(&(src as u32 + 1))
            .context("Missing page")?;
        content::pdf_runs(&mut doc, id, None)
    }
    pub fn apply_text(&mut self, changes: Changes, renderer: &Renderer) -> Result<()> {
        let index = self.project.page;
        let src = self.project.source_index(index);
        let old = self.project.edits.remove(&src);
        if !changes.is_empty() {
            self.project.edits.insert(src, changes);
        }
        // Validate the actual output and render before committing the edit.
        let result = self
            .project
            .validate_edits()
            .and_then(|_| self.page_png(index, renderer));
        if let Err(e) = result {
            self.project.edits.remove(&src);
            if let Some(old) = old {
                self.project.edits.insert(src, old);
            }
            return Err(e);
        }
        Ok(())
    }
    pub fn page_png(&mut self, i: usize, renderer: &Renderer) -> Result<Vec<u8>> {
        let file = self.dir.join(self.project.preview_name(i));
        if file.is_file() {
            return Ok(fs::read(file)?);
        }
        let src = self.project.source_index(i);
        let changes = self.project.edits.get(&src);
        let buf = if let Some(deck) = self.deck.as_mut() {
            deck.render(src, renderer, changes, 2016)?
        } else {
            render_pdf(&self.source(), src, changes, 2048)?
        };
        atomic(&file, &buf)?;
        Ok(buf)
    }
    pub fn save_copy(&self) -> Result<Vec<u8>> {
        if self.board() {
            return Ok(serde_json::to_vec(&self.project)?);
        }
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        let opt = zip::write::SimpleFileOptions::default();
        zip.start_file("project.json", opt)?;
        serde_json::to_writer(&mut zip, &self.project)?;
        zip.start_file("original", opt)?;
        std::io::copy(&mut fs::File::open(self.source())?, &mut zip)?;
        Ok(zip.finish()?.into_inner())
    }
    pub fn export(&mut self, format: &str, r: &Renderer) -> Result<Vec<u8>> {
        if format == "justrite" {
            return self.save_copy();
        }
        let redact = self
            .project
            .pages
            .iter()
            .flatten()
            .any(|i| i.kind == "Redact");
        ensure!(
            !redact || (format == "pdf" && self.project.kind == "pdf"),
            "Export redactions as a flattened PDF"
        );
        let mut layers = vec![];
        for (i, items) in self.project.pages.iter().enumerate() {
            if !self.board() && items.is_empty() {
                continue;
            }
            let area = self.area(i);
            let size = area.size();
            let svg = drawing::svg(items, area, false, self.board());
            if self.board() && format == "svg" {
                return Ok(svg.into_bytes());
            }
            let scale = (2560. / size.x.max(size.y)).min(3.);
            let png = r.png(
                &svg,
                (size.x * scale).max(1.) as u32,
                (size.y * scale).max(1.) as u32,
            )?;
            if self.board() && format == "png" {
                return Ok(png);
            }
            layers.push((i, png));
        }
        if format == "pptx" {
            return self
                .deck
                .as_mut()
                .context("Open a presentation first")?
                .annotate(layers, &self.project.edits, &self.project.order);
        }
        ensure!(format == "pdf", "Unknown export format");
        if self.board() {
            return pdf::images(&[layers.remove(0).1], "", &Value::Null);
        }
        if self.project.kind == "pdf" && !redact {
            if layers.is_empty() && self.project.order.is_empty() && self.project.edits.is_empty() {
                return Ok(fs::read(self.source())?);
            }
            let mut mapping = json!({});
            let mut overlays = vec![];
            for (i, data) in layers {
                mapping[(i + 1).to_string()] = json!(overlays.len());
                overlays.push(data)
            }
            let doc =
                content::pdf_document(&self.source(), &self.project.edits, &self.project.order)?;
            return pdf::edit_document(doc, "annotate", &json!({"layers":mapping}), &overlays);
        }
        let dims = self
            .project
            .sizes
            .iter()
            .map(|[w, h]| [w * 0.67, h * 0.67])
            .collect::<Vec<_>>();
        let pages = (0..self.project.pages.len()).map(|i| -> Result<image::DynamicImage> {
            let mut img = image::load_from_memory(&self.page_png(i, r)?)?.into_rgba8();
            if let Some((_, layer)) = layers.iter().find(|p| p.0 == i) {
                let fg = image::load_from_memory(layer)?.resize_exact(
                    img.width(),
                    img.height(),
                    image::imageops::FilterType::Triangle,
                );
                image::imageops::overlay(&mut img, &fg.to_rgba8(), 0, 0);
            }
            Ok(image::DynamicImage::ImageRgba8(img))
        });
        pdf::image_pages(pages, "", &json!(dims))
    }
}

pub fn render_pdf(
    source: &Path,
    index: usize,
    changes: Option<&Changes>,
    edge: u32,
) -> Result<Vec<u8>> {
    let work = tempfile::tempdir()?;
    let path = if let Some(changes) = changes {
        let mut doc = content::pdf_document(source, &Edits::from([(index, changes.clone())]), &[])?;
        let path = work.path().join("edited.pdf");
        doc.save(&path)?;
        path
    } else {
        source.to_owned()
    };
    #[cfg(unix)]
    if std::env::var_os("JUSTRITE_BUILTIN_PDF").is_some() || tools::executable("pdftoppm").is_none()
    {
        return portable_pdf(&path, index, edge);
    }
    let n = (index + 1).to_string();
    tools::run(
        work.path(),
        "pdftoppm",
        &[
            "-f",
            &n,
            "-l",
            &n,
            "-singlefile",
            "-cropbox",
            "-scale-to",
            &edge.to_string(),
            "-png",
            &path.to_string_lossy(),
            "page",
        ],
    )?;
    Ok(fs::read(work.path().join("page.png"))?)
}

// A relocated Unix package can render pages without installing extra tools.
#[cfg(unix)]
fn portable_pdf(path: &Path, index: usize, edge: u32) -> Result<Vec<u8>> {
    use hayro::{hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE};
    let doc = Pdf::new(fs::read(path)?).map_err(|e| anyhow::anyhow!("Cannot open PDF: {e:?}"))?;
    let page = doc.pages().get(index).context("Missing PDF page")?;
    let (width, height) = page.render_dimensions();
    ensure!(
        width.is_finite() && height.is_finite() && width > 0. && height > 0.,
        "Invalid PDF page dimensions"
    );
    let scale = edge.clamp(1, 4096) as f32 / width.max(height);
    let image = hayro::render(
        page,
        &hayro::RenderCache::new(),
        &Default::default(),
        &Default::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    image
        .into_png()
        .map_err(|e| anyhow::anyhow!("PDF preview failed: {e:?}"))
}

#[cfg(all(unix, test))]
#[test]
fn portable_renderer_needs_no_external_process() -> Result<()> {
    let work = tempfile::tempdir()?;
    let path = work.path().join("Slide 1.pdf");
    fs::write(&path, pdf::sample("Notes.pdf")?)?;
    let img = image::load_from_memory(&portable_pdf(&path, 0, 600)?)?.into_rgb8();
    ensure!((599..=601).contains(&img.height().max(img.width())));
    ensure!(img.pixels().any(|p| p.0[0] < 180));
    ensure!(portable_pdf(&path, usize::MAX, 300).is_err());
    Ok(())
}

// For large PDFs let Poppler inspect just the page tree. This avoids loading
// image streams for the entire document merely to open the first page.
fn pdf_sizes(path: &Path) -> Result<Vec<[f32; 2]>> {
    if path.metadata()?.len() >= 4 * 1024 * 1024
        && (!cfg!(unix) || std::env::var_os("JUSTRITE_BUILTIN_PDF").is_none())
    {
        let work = tempfile::tempdir()?;
        if let Ok(log) = tools::run(
            work.path(),
            "pdfinfo",
            &["-f", "1", "-l", "1000000", "-box", &path.to_string_lossy()],
        ) {
            if log
                .lines()
                .any(|s| s.starts_with("Encrypted:") && s.contains("yes"))
            {
                bail!("Unlock this document before editing it.")
            }
            if let Some(sizes) = poppler_sizes(&log) {
                return Ok(sizes);
            }
        }
    }
    let doc = pdf::load(path)?;
    let mut sizes = vec![];
    for (_, id) in doc.get_pages() {
        let [x, y, x2, y2] = pdf::bounds(&doc, id)?;
        let rotation = pdf::inherit(&doc, id, b"Rotate")
            .and_then(|v| v.as_i64().ok())
            .unwrap_or(0);
        sizes.push(normalize(x2 - x, y2 - y, rotation));
    }
    Ok(sizes)
}
fn normalize(mut w: f32, mut h: f32, rotation: i64) -> [f32; 2] {
    if rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut w, &mut h)
    }
    let scale = 1440. / w.max(h);
    [w * scale, h * scale]
}
fn poppler_sizes(log: &str) -> Option<Vec<[f32; 2]>> {
    let n = log
        .lines()
        .find_map(|s| s.strip_prefix("Pages:"))?
        .trim()
        .parse::<usize>()
        .ok()?;
    if n == 0 || n > 1_000_000 {
        return None;
    }
    let mut pages = vec![None; n];
    let mut angles = vec![None; n];
    for line in log.lines().filter(|s| s.starts_with("Page ")) {
        let mut f = line.split_ascii_whitespace().skip(1);
        let idx = f.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        match f.next()? {
            "rot:" => *angles.get_mut(idx)? = Some(f.next()?.parse().ok()?),
            "CropBox:" => {
                let mut num = || f.next()?.parse::<f32>().ok();
                let (x, y) = (num()?, num()?);
                *pages.get_mut(idx)? = Some((num()? - x, num()? - y))
            }
            _ => {}
        }
    }
    pages
        .into_iter()
        .zip(angles)
        .map(|(area, angle)| {
            let (w, h) = area?;
            Some(normalize(w, h, angle?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_pdf_metadata_keeps_rotated_crop_size() {
        let log = "Pages: 2\nPage   1 rot: 90\nPage  2 rot: 0\nPage    1 CropBox:   10.00   20.00 410.00 820.00\nPage  2 CropBox: 0 0 400 600\n";
        let sizes = poppler_sizes(log).unwrap();
        assert_eq!(sizes[0], [1440., 720.]);
        assert!((sizes[1][0] - 960.).abs() < 0.01);
        assert!(poppler_sizes("Pages: 2\nPage   1 rot: 90").is_none());
    }
}
