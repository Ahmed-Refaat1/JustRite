//! Read OOXML parts without executing macros or resolving external relationships.
//! On export, copy the original package and add transparent pictures above each
//! annotated slide. This preserves the deck's text, themes, notes and transitions.
use super::content::{self, Changes, Edits, Run};
use super::drawing::{Renderer, esc};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use roxmltree::{Document, Node};
use std::{
    collections::HashMap,
    fmt::Write as _,
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
type Parts = ZipArchive<std::io::BufReader<std::fs::File>>;
type Links = HashMap<String, String>;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DRAW: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PRES: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
fn part(zip: &mut Parts, path: &str) -> Result<Vec<u8>> {
    let mut file = zip
        .by_name(path)
        .with_context(|| format!("Missing PowerPoint part {path}"))?;
    ensure!(
        file.size() < 64 * 1024 * 1024,
        "Presentation part exceeds 64 MB"
    );
    let mut data = vec![];
    let mut input = (&mut file).take(64 * 1024 * 1024);
    input.read_to_end(&mut data)?;
    ensure!(
        data.len() < 64 * 1024 * 1024,
        "Presentation part exceeds 64 MB"
    );
    Ok(data)
}
fn xml(z: &mut Parts, p: &str) -> Result<String> {
    Ok(String::from_utf8(part(z, p)?)?)
}
fn relpath(p: &str) -> String {
    let (dir, file) = p.rsplit_once('/').unwrap_or(("", p));
    format!("{dir}/_rels/{file}.rels")
}
fn links(z: &mut Parts, p: &str) -> Result<Links> {
    let data = xml(z, &relpath(p))?;
    let doc = Document::parse(&data)?;
    let mut result = Links::new();
    for n in doc.root_element().children().filter(Node::is_element) {
        if n.attribute("TargetMode") == Some("External") {
            continue;
        }
        if let (Some(id), Some(target)) = (n.attribute("Id"), n.attribute("Target")) {
            let mut dirs: Vec<_> = if target.starts_with('/') {
                vec![]
            } else {
                p.split('/').collect()
            };
            dirs.pop();
            for d in target.split('/') {
                match d {
                    ".." => {
                        dirs.pop();
                    }
                    "" | "." => {}
                    s => dirs.push(s),
                }
            }
            result.insert(id.to_string(), dirs.join("/"));
        }
    }
    Ok(result)
}
fn child<'a>(n: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.tag_name().name() == name)
}
fn find<'a>(n: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    n.descendants().find(|c| c.tag_name().name() == name)
}
fn num(n: Node, key: &str) -> f32 {
    n.attribute(key).and_then(|x| x.parse().ok()).unwrap_or(0.)
}
fn color(n: Node, theme: &Links, def: &str) -> String {
    if let Some(rgb) = find(n, "srgbClr")
        .and_then(|n| n.attribute("val"))
        .filter(|s| s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return format!("#{rgb}");
    }
    if let Some(s) = find(n, "schemeClr").and_then(|n| n.attribute("val"))
        && let Some(c) = theme.get(match s {
            "tx1" => "dk1",
            "bg1" => "lt1",
            "tx2" => "dk2",
            "bg2" => "lt2",
            _ => s,
        })
    {
        return c.clone();
    }
    def.into()
}
#[derive(Clone, Copy)]
struct Transform {
    x: f32,
    y: f32,
    sx: f32,
    sy: f32,
}
fn rect(n: Node, tr: Transform) -> Option<[f32; 4]> {
    let xf = find(n, "xfrm")?;
    let o = child(xf, "off")?;
    let e = child(xf, "ext")?;
    Some([
        tr.x + num(o, "x") * tr.sx,
        tr.y + num(o, "y") * tr.sy,
        num(e, "cx") * tr.sx,
        num(e, "cy") * tr.sy,
    ])
}
fn paragraphs(n: Node, area: [f32; 4], scale: f32, theme: &Links, title: bool) -> String {
    let [x, y, w, h] = area;
    let mut lines = vec![];
    let mut height = 0.;
    for p in n.children().filter(|c| c.tag_name().name() == "p") {
        let text = p
            .descendants()
            .filter(|c| c.tag_name().name() == "t")
            .filter_map(|c| c.text())
            .collect::<String>();
        if text.is_empty() {
            continue;
        }
        let r = find(p, "rPr").or_else(|| find(p, "defRPr")).unwrap_or(p);
        let sz = num(r, "sz") / 100.;
        let font = if sz > 0. {
            sz
        } else if title {
            32.
        } else {
            18.
        } * 12700.
            * scale;
        let c = color(r, theme, "#172237");
        let align = child(p, "pPr")
            .and_then(|n| n.attribute("algn"))
            .unwrap_or("l");
        let weight = if r.attribute("b") == Some("1") || title {
            700
        } else {
            400
        };
        let cols = ((w - 12.) / (font * 0.5)).max(1.) as usize;
        let mut line = if find(p, "buChar").is_some() {
            "• ".to_string()
        } else {
            String::new()
        };
        for word in text.split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() > cols {
                lines.push((line, font, c.clone(), weight, align));
                height += font * 1.12;
                line = String::new()
            }
            if !line.is_empty() {
                line.push(' ')
            }
            line += word;
        }
        lines.push((line, font, c, weight, align));
        height += font * 1.12;
    }
    let anchor = find(n, "bodyPr").and_then(|b| b.attribute("anchor"));
    let mut pos = y + match anchor {
        Some("ctr") => (h - height) * 0.5,
        Some("b") => h - height,
        _ if title => (h - height) * 0.5,
        _ => 4.,
    };
    let mut out = String::new();
    for (s, font, c, weight, align) in lines {
        let (x, anchor) = match align {
            "ctr" => (x + w / 2., "middle"),
            "r" => (x + w - 7., "end"),
            _ => (x + 7., "start"),
        };
        pos += font;
        let _ = write!(
            out,
            r#"<text font-family="Inter, sans-serif" x="{x}" y="{pos}" text-anchor="{anchor}" fill="{c}" font-weight="{weight}" font-size="{font}">{}</text>"#,
            esc(&s)
        );
        pos += font * 0.12;
    }
    out
}
pub struct Deck {
    parts: Parts,
    pub slides: Vec<String>,
    pub width: f32,
    pub height: f32,
    theme: Links,
}
impl Deck {
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let mut parts = ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?))?;
        ensure!(parts.len() <= 20000, "Too many parts in PowerPoint file");
        let presentation = "ppt/presentation.xml";
        let data = xml(&mut parts, presentation)?;
        let doc = Document::parse(&data)?;
        let root = doc.root_element();
        let size = find(root, "sldSz").context("Slide size missing")?;
        let (width, height) = (num(size, "cx"), num(size, "cy"));
        ensure!(
            width > 0. && height > 0. && (0.1..10.).contains(&(width / height)),
            "Invalid slide size"
        );
        let map = links(&mut parts, presentation)?;
        let mut slides = vec![];
        for n in root
            .descendants()
            .filter(|n| n.tag_name().name() == "sldId")
        {
            let id = n
                .attribute((REL, "id"))
                .context("Slide without relationship")?;
            slides.push(map.get(id).context("Slide not found")?.clone());
        }
        ensure!(
            !slides.is_empty() && slides.len() <= 2000,
            "Expected 1 to 2000 slides"
        );
        let mut theme = Links::from([
            ("dk1".into(), "#162037".into()),
            ("lt1".into(), "#ffffff".into()),
        ]);
        if let Ok(data) = xml(&mut parts, "ppt/theme/theme1.xml")
            && let Ok(doc) = Document::parse(&data)
            && let Some(scheme) = find(doc.root_element(), "clrScheme")
        {
            for n in scheme.children().filter(Node::is_element) {
                let key = n.tag_name().name().to_string();
                if find(n, "srgbClr").is_some() {
                    theme.insert(key, color(n, &theme, "#333333"));
                }
            }
        }
        Ok(Self {
            parts,
            slides,
            width,
            height,
            theme,
        })
    }
    pub fn size(&self) -> [f32; 2] {
        let k = 1440. / self.width.max(self.height);
        [self.width * k, self.height * k]
    }
    pub fn text(&mut self, i: usize) -> Result<Vec<Run>> {
        let data = xml(
            &mut self.parts,
            self.slides.get(i).context("Missing slide")?,
        )?;
        Ok(content::slide_runs(&data, None)?.0)
    }
    pub fn render(
        &mut self,
        i: usize,
        renderer: &Renderer,
        changes: Option<&Changes>,
        edge: u32,
    ) -> Result<Vec<u8>> {
        let path = self.slides.get(i).context("Missing slide")?.clone();
        let mut data = xml(&mut self.parts, &path)?;
        if changes.is_some() {
            data = content::slide_runs(&data, changes)?.1;
        }
        let doc = Document::parse(&data)?;
        let root = doc.root_element();
        let rel = links(&mut self.parts, &path).unwrap_or_default();
        let layout = rel
            .values()
            .find(|s| s.contains("slideLayouts/"))
            .and_then(|p| xml(&mut self.parts, p).ok());
        let layout = layout.as_ref().and_then(|s| Document::parse(s).ok());
        let [w, h] = self.size();
        let scale = w / self.width;
        let tr = Transform {
            x: 0.,
            y: 0.,
            sx: scale,
            sy: scale,
        };
        let bg = find(root, "bg")
            .or_else(|| layout.as_ref().and_then(|d| find(d.root_element(), "bg")))
            .map(|n| color(n, &self.theme, "#ffffff"))
            .unwrap_or("#ffffff".into());
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}"><rect width="100%" height="100%" fill="{bg}"/>"#
        );
        let tree = find(root, "spTree").context("Slide missing its drawing tree")?;
        self.shapes(tree, tr, layout.as_ref(), &rel, &mut out, 0)?;
        out.push_str("</svg>");
        let k = edge as f32 / w.max(h);
        renderer.png(&out, (w * k).round() as u32, (h * k).round() as u32)
    }
    fn shapes(
        &mut self,
        tree: Node,
        tr: Transform,
        layout: Option<&Document>,
        rel: &Links,
        out: &mut String,
        depth: usize,
    ) -> Result<()> {
        ensure!(depth < 30, "Slide groups nested too deeply");
        for node in tree.children().filter(Node::is_element) {
            let tag = node.tag_name().name();
            if !matches!(tag, "sp" | "pic" | "grpSp" | "cxnSp" | "graphicFrame") {
                continue;
            }
            let ph = find(node, "ph");
            let title =
                ph.is_some_and(|p| matches!(p.attribute("type"), Some("title" | "ctrTitle")));
            let fallback = ph
                .and_then(|p| {
                    layout?
                        .descendants()
                        .find(|n| {
                            n.tag_name().name() == "ph" && n.attribute("idx") == p.attribute("idx")
                        })?
                        .ancestors()
                        .find(|n| n.tag_name().name() == "sp")
                })
                .and_then(|n| rect(n, tr));
            let [sw, sh] = self.size();
            let a = rect(node, tr).or(fallback).unwrap_or(if title {
                [sw * 0.06, sh * 0.07, sw * 0.88, sh * 0.14]
            } else {
                [sw * 0.06, sh * 0.25, sw * 0.88, sh * 0.67]
            });
            let [x, y, w, h] = a;
            if tag == "grpSp" {
                if let Some(xf) = find(node, "xfrm")
                    && let (Some(o), Some(e)) = (child(xf, "chOff"), child(xf, "chExt"))
                {
                    let sx = w / num(e, "cx").max(1.);
                    let sy = h / num(e, "cy").max(1.);
                    self.shapes(
                        node,
                        Transform {
                            x: x - num(o, "x") * sx,
                            y: y - num(o, "y") * sy,
                            sx,
                            sy,
                        },
                        layout,
                        rel,
                        out,
                        depth + 1,
                    )?;
                }
                continue;
            }
            let rot = find(node, "xfrm")
                .map(|n| num(n, "rot") / 60000.)
                .unwrap_or(0.);
            let _ = write!(
                out,
                r#"<g transform="rotate({rot} {} {})">"#,
                x + w / 2.,
                y + h / 2.
            );
            if tag == "pic" {
                if let Some(img) = find(node, "blip")
                    .and_then(|n| n.attribute((REL, "embed")))
                    .and_then(|s| rel.get(s))
                    && let Ok(bytes) = part(&mut self.parts, img)
                {
                    let mime = if bytes.starts_with(b"\xff\xd8") {
                        "jpeg"
                    } else {
                        "png"
                    };
                    let _ = write!(
                        out,
                        r#"<image x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="none" xlink:href="data:image/{mime};base64,{}"/>"#,
                        STANDARD.encode(bytes)
                    );
                }
            } else if let Some(table) = find(node, "tbl") {
                let rows: Vec<_> = table
                    .children()
                    .filter(|n| n.tag_name().name() == "tr")
                    .collect();
                let rh = h / rows.len().max(1) as f32;
                for (i, row) in rows.iter().enumerate() {
                    let cells: Vec<_> = row
                        .children()
                        .filter(|n| n.tag_name().name() == "tc")
                        .collect();
                    let cw = w / cells.len().max(1) as f32;
                    for (j, c) in cells.iter().enumerate() {
                        let (x, y) = (x + cw * j as f32, y + rh * i as f32);
                        let _ = write!(
                            out,
                            r##"<rect x="{x}" y="{y}" width="{cw}" height="{rh}" fill="#f6f8fc" stroke="#a7b2c9"/>"##
                        );
                        if let Some(body) = child(*c, "txBody") {
                            out.push_str(&paragraphs(
                                body,
                                [x, y, cw, rh],
                                tr.sy,
                                &self.theme,
                                false,
                            ));
                        }
                    }
                }
            } else {
                let prop = child(node, "spPr").unwrap_or(node);
                let shape = find(prop, "prstGeom")
                    .and_then(|n| n.attribute("prst"))
                    .unwrap_or("");
                let fill = child(prop, "solidFill")
                    .or_else(|| {
                        if child(prop, "noFill").is_none() {
                            find(node, "fillRef")
                        } else {
                            None
                        }
                    })
                    .map(|n| color(n, &self.theme, "none"))
                    .unwrap_or("none".into());
                let border = child(prop, "ln")
                    .filter(|l| child(*l, "noFill").is_none())
                    .map(|n| color(n, &self.theme, "#526482"))
                    .unwrap_or("none".into());
                if tag == "cxnSp" || shape == "line" {
                    let _ = write!(
                        out,
                        r##"<path d="M{x} {y} l{w} {h}" stroke="#65738e" stroke-width="2"/>"##
                    );
                } else if shape == "ellipse" {
                    let _ = write!(
                        out,
                        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}" stroke="{border}"/>"#,
                        x + w / 2.,
                        y + h / 2.,
                        w / 2.,
                        h / 2.
                    );
                } else {
                    let _ = write!(
                        out,
                        r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" fill="{fill}" stroke="{border}"/>"#,
                        if shape == "roundRect" { 12 } else { 0 }
                    );
                }
                if let Some(body) = child(node, "txBody") {
                    out.push_str(&paragraphs(body, a, tr.sy, &self.theme, title));
                }
            }
            out.push_str("</g>");
        }
        Ok(())
    }
    pub fn annotate(
        &mut self,
        layers: Vec<(usize, Vec<u8>)>,
        edits: &Edits,
        order: &[usize],
    ) -> Result<Vec<u8>> {
        let mut replacements: HashMap<String, Vec<u8>> = HashMap::new();
        let mut types = xml(&mut self.parts, "[Content_Types].xml")?;
        if !order.is_empty() {
            let name = "ppt/presentation.xml";
            let data = xml(&mut self.parts, name)?;
            replacements.insert(
                name.to_owned(),
                content::slide_order(&data, order)?.into_bytes(),
            );
        }
        for (&i, changes) in edits {
            let path = self.slides.get(i).context("Slide missing")?.clone();
            let data = xml(&mut self.parts, &path)?;
            replacements.insert(
                path,
                content::slide_runs(&data, Some(changes))?.1.into_bytes(),
            );
        }
        let mut next_id = 1;
        for (i, png) in layers {
            let path = self.slides[order.get(i).copied().unwrap_or(i)].clone();
            let rp = relpath(&path);
            let mut data = if let Some(b) = replacements.remove(&path) {
                String::from_utf8(b)?
            } else {
                xml(&mut self.parts, &path)?
            };
            let mut rel = xml(&mut self.parts, &rp)
                .unwrap_or_else(|_| format!(r#"<Relationships xmlns="{PKG}"></Relationships>"#));
            let id = uuid::Uuid::new_v4().simple().to_string();
            let media = format!("jr-{id}.png");
            let doc = Document::parse(&data)?;
            let tree = find(doc.root_element(), "spTree").context("Missing shape tree")?;
            for id in doc
                .descendants()
                .filter(|n| n.tag_name().name() == "cNvPr")
                .filter_map(|n| n.attribute("id")?.parse::<u64>().ok())
            {
                next_id = next_id.max(id.saturating_add(1));
            }

            let range = tree.range();
            let at = range.start
                + data[range.clone()]
                    .rfind("</")
                    .context("Empty shape tree")?;
            let at = tree
                .children()
                .find(|c| c.tag_name().name() == "extLst")
                .map_or(at, |n| n.range().start);
            let pic = format!(
                r#"<p:pic xmlns:p="{PRES}" xmlns:a="{DRAW}" xmlns:r="{REL}"><p:nvPicPr><p:cNvPr id="{next_id}" name="JustRite annotations"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="jr{id}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
                self.width as u64, self.height as u64
            );
            data.insert_str(at, &pic);
            let relation = format!(
                r#"<Relationship xmlns="{PKG}" Id="jr{id}" Type="{REL}/image" Target="../media/{media}"/>"#
            );
            if let Some(at) = rel.rfind("</") {
                rel.insert_str(at, &relation)
            } else {
                rel = format!(r#"<Relationships xmlns="{PKG}">{relation}</Relationships>"#)
            }
            types.insert_str(types.rfind("</").context("Invalid content types")?,&format!(r#"<Override xmlns="http://schemas.openxmlformats.org/package/2006/content-types" PartName="/ppt/media/{media}" ContentType="image/png"/>"#));
            replacements.insert(path, data.into_bytes());
            replacements.insert(rp, rel.into_bytes());
            replacements.insert(format!("ppt/media/{media}"), png);
        }
        replacements.insert("[Content_Types].xml".into(), types.into_bytes());
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for k in 0..self.parts.len() {
            let f = self.parts.by_index(k)?;
            if !replacements.contains_key(f.name()) {
                zip.raw_copy_file(f)?;
            }
        }
        for (path, data) in replacements {
            zip.start_file(path, SimpleFileOptions::default())?;
            zip.write_all(&data)?;
        }
        Ok(zip.finish()?.into_inner())
    }
}
