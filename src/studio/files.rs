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
    io::{Cursor, Read, Write},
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
            i.image = STANDARD.encode(png.into_inner())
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
        let bytes = fs::read(path)?;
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
                    let doc = pdf::load(path)?;
                    let mut sizes = vec![];
                    for (_, id) in doc.get_pages() {
                        let [x, y, x2, y2] = pdf::bounds(&doc, id)?;
                        let (mut w, mut h) = (x2 - x, y2 - y);
                        if pdf::inherit(&doc, id, b"Rotate")
                            .and_then(|v| v.as_i64().ok())
                            .unwrap_or(0)
                            .rem_euclid(180)
                            == 90
                        {
                            std::mem::swap(&mut w, &mut h)
                        }
                        let scale = 1440. / w.max(h);
                        sizes.push([w * scale, h * scale]);
                    }
                    sizes
                } else {
                    let deck = Deck::open(bytes.clone())?;
                    let sizes = vec![deck.size(); deck.slides.len()];
                    file.deck = Some(deck);
                    sizes
                };
                file.project.pages = vec![vec![]; sizes.len()];
                file.project.sizes = sizes;
                original = Some(bytes);
            }
            "json"
                if path.file_name().is_some_and(|s| s == "project.json")
                    && path.parent().and_then(Path::parent) == Some(root) =>
            {
                file.dir = path.parent().unwrap().to_path_buf();
                file.persisted = true;
                file.project = serde_json::from_slice(&bytes)?;
            }
            "justrite" if bytes.starts_with(b"PK") => {
                let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
                let mut data = vec![];
                zip.by_name("project.json")?
                    .take(256 * 1024 * 1024 + 1)
                    .read_to_end(&mut data)?;
                file.project = serde_json::from_slice(&data)?;
                if file.project.kind != "board" {
                    let mut data = vec![];
                    zip.by_name("original")?
                        .take(256 * 1024 * 1024 + 1)
                        .read_to_end(&mut data)?;
                    ensure!(
                        data.len() <= 256 * 1024 * 1024,
                        "The embedded document exceeds 256 MB"
                    );
                    original = Some(data);
                }
            }
            "justrite" | "excalidraw" | "board" => {
                let value: Value = serde_json::from_slice(&bytes)?;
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
        ensure!(
            matches!(p.kind.as_str(), "board" | "pdf" | "pptx")
                && p.pages.len() == p.sizes.len()
                && p.page < p.pages.len()
                && p.sizes.iter().flatten().all(|v| *v >= 1. && *v < 20000.),
            "Invalid page data"
        );
        fs::create_dir_all(&file.dir)?;
        if let Some(bytes) = original {
            atomic(&file.source(), &bytes)?;
        }

        if p.kind == "pptx" && file.deck.is_none() {
            file.deck = Some(Deck::open(fs::read(file.source())?)?);
        }
        if let Some(deck) = &file.deck {
            ensure!(deck.slides.len() == p.pages.len(), "Slide count changed");
        }
        if p.kind == "pdf" && kind != "pdf" {
            ensure!(
                pdf::load(&file.source())?.get_pages().len() == p.pages.len(),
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
        atomic(
            &self.dir.join("project.json"),
            &serde_json::to_vec(&self.project)?,
        )?;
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
    pub fn page_png(&mut self, i: usize, renderer: &Renderer) -> Result<Vec<u8>> {
        let file = self.dir.join(format!("render-{i}.png"));
        if file.is_file() {
            return Ok(fs::read(file)?);
        }
        if let Some(deck) = self.deck.as_mut() {
            let buf = deck.render(i, renderer)?;
            atomic(&file, &buf)?;
            return Ok(buf);
        }
        let n = (i + 1).to_string();
        tools::run(
            &self.dir,
            "pdftoppm",
            &[
                "-f",
                &n,
                "-l",
                &n,
                "-singlefile",
                "-cropbox",
                "-scale-to",
                "2048",
                "-png",
                "original.pdf",
                &format!("render-{i}"),
            ],
        )?;
        Ok(fs::read(file)?)
    }
    pub fn save_copy(&self) -> Result<Vec<u8>> {
        let data = serde_json::to_vec(&self.project)?;
        if self.board() {
            return Ok(data);
        }
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        let opt = zip::write::SimpleFileOptions::default();
        zip.start_file("project.json", opt)?;
        zip.write_all(&data)?;
        zip.start_file("original", opt)?;
        zip.write_all(&fs::read(self.source())?)?;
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
                .annotate(&layers);
        }
        ensure!(format == "pdf", "Unknown export format");
        if self.board() {
            return pdf::images(&[layers.remove(0).1], "", &Value::Null);
        }
        if self.project.kind == "pdf" && !redact {
            if layers.is_empty() {
                return Ok(fs::read(self.source())?);
            }
            let mut mapping = json!({});
            let mut overlays = vec![];
            for (i, data) in layers {
                mapping[(i + 1).to_string()] = json!(overlays.len());
                overlays.push(data)
            }
            return pdf::edit(
                &self.source(),
                "annotate",
                &json!({"layers":mapping}),
                &overlays,
            );
        }
        let mut pics = vec![];
        let mut dims = vec![];
        for i in 0..self.project.pages.len() {
            let mut img = image::load_from_memory(&self.page_png(i, r)?)?.into_rgba8();
            if let Some((_, layer)) = layers.iter().find(|p| p.0 == i) {
                let fg = image::load_from_memory(layer)?.resize_exact(
                    img.width(),
                    img.height(),
                    image::imageops::FilterType::Triangle,
                );
                image::imageops::overlay(&mut img, &fg.to_rgba8(), 0, 0);
            }
            let mut png = Cursor::new(Vec::new());
            img.write_to(&mut png, image::ImageFormat::Png)?;
            pics.push(png.into_inner());
            let [w, h] = self.project.sizes[i];
            dims.push([w * 0.67, h * 0.67]);
        }
        pdf::images(&pics, "", &json!(dims))
    }
}
