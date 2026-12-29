//! Offline checks used by the packaged executable as well as cargo test.
use super::{
    drawing::{self, Item, RED, Renderer},
    files::File,
    shapes::LIBRARY,
};
use crate::{pdf, tools};
use anyhow::{Context, Result, ensure};
use egui::pos2;
use std::fs;

fn pencil() -> Item {
    let start = pos2(122., 216.);
    let mut ink = Item::new(1, "Pencil", start, start, RED);
    ink.width = 5.;
    ink.color = 0x9e20b3;
    ink.exact_color = true;
    for n in 0..=235 {
        let t = n as f32;
        ink.append(pos2(122. + t, 216. + 6. * (t / 32.).sin()), 0.3 + t / 440.);
    }
    ink
}

fn check_page(root: &std::path::Path, name: &str, page: u32) -> Result<String> {
    let builtin = cfg!(unix) && std::env::var_os("JUSTRITE_BUILTIN_PDF").is_some();
    if cfg!(windows) || (!builtin && tools::executable("qpdf").is_some()) {
        tools::run(root, "qpdf", &["--check", name])?;
    }
    if cfg!(windows) || (!builtin && tools::executable("pdftotext").is_some()) {
        let n = page.to_string();
        tools::run(root, "pdftotext", &["-f", &n, "-l", &n, name, "-"])
    } else {
        Ok(pdf::load(&root.join(name))?.extract_text(&[page])?)
    }
}

pub fn diagnostics() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let r = Renderer::new();
    for (k, s) in LIBRARY.iter().enumerate() {
        let art = r.raster(&drawing::palette_item(k, false), 162, 108)?;
        ensure!(
            art.pixels().iter().any(|pixel| pixel.alpha() > 0),
            "Empty symbol {}",
            s.name
        );
    }
    let mut board = File::blank(root, true);
    board.project.pages[0].push(pencil());
    board.save()?;
    let mut projects = super::library::entries(root, false)?;
    ensure!(projects.len() == 1, "Missing board on Home");
    projects.remove(0).move_to(root, true)?;
    ensure!(
        super::library::entries(root, false)?.is_empty(),
        "Board stayed on Home"
    );
    let mut trash = super::library::entries(root, true)?;
    ensure!(trash.len() == 1, "Board missing in Trash");
    trash.remove(0).move_to(root, false)?;
    let board2 = File::open(root, &board.dir.join("project.json"))?;
    ensure!(
        String::from_utf8(board.export("svg", &r)?)?.contains("#9e20b3"),
        "Custom ink missing from SVG"
    );
    ensure!(
        board2.project.pages[0]
            .last()
            .is_some_and(|i| i.pressure.len() == 236 && i.exact_color && i.color == 0x9e20b3),
        "Lost pencil pressure"
    );
    let png = board.export("png", &r)?;
    ensure!(
        image::load_from_memory(&png)?.width() > 600,
        "Board export failed"
    );

    let pptx = root.join("example.pptx");
    let deck = include_bytes!("../../tests/fixtures/annotation.pptx");
    fs::write(&pptx, deck)?;
    let mut slides = File::open(root, &pptx).context("Opening PowerPoint")?;
    ensure!(slides.project.pages.len() == 2, "Expected two slides");
    let first = slides.page_png(0, &r)?;
    let second = slides.page_png(1, &r)?;
    ensure!(first != second, "Slides appear identical");
    slides.project.pages[1].push(pencil());
    let annotated = root.join("marked.pptx");
    fs::write(&annotated, slides.export("pptx", &r)?)?;
    let mut reopened = File::open(root, &annotated)?;
    ensure!(
        first == reopened.page_png(0, &r)? && second != reopened.page_png(1, &r)?,
        "Incorrect PowerPoint annotation placement"
    );
    slides.project.page = 1;
    let key = slides
        .text_runs()?
        .iter()
        .find(|r| r.original == "Cache")
        .context("Missing slide text")?
        .key;
    slides.apply_text([(key, "RAM & SSD".to_owned())].into(), &r)?;
    slides.project.move_page(0);
    let changed = root.join("reordered.pptx");
    fs::write(&changed, slides.export("pptx", &r)?)?;
    let mut restored = File::open(root, &changed)?;
    ensure!(
        restored
            .text_runs()?
            .iter()
            .any(|r| r.original == "RAM & SSD"),
        "PPTX source edit lost"
    );
    ensure!(
        restored.page_png(1, &r)? == first,
        "PowerPoint order or ink location changed"
    );
    ensure!(fs::read(pptx)? == deck, "Source PowerPoint changed");

    let original = pdf::sample("Quarterly report.pdf")?;
    let src = root.join("original.pdf");
    fs::write(&src, &original)?;
    let mut paper = File::open(root, &src)?;
    let before = paper.page_png(0, &r).context("PDF rendering")?;
    paper.project.pages[0].push(pencil());
    let editable = root.join("project.justrite");
    fs::write(&editable, paper.export("justrite", &r)?)?;
    let mut loaded = File::open(root, &editable)?;
    ensure!(
        loaded.project.pages[0][0].points.len() == 236,
        "Editable annotation missing"
    );
    let result = root.join("marked.pdf");
    fs::write(&result, loaded.export("pdf", &r)?)?;
    ensure!(
        check_page(root, "marked.pdf", 1)?.contains("Quarterly"),
        "Original PDF text missing"
    );
    let mut copy = File::open(root, &result)?;
    ensure!(before != copy.page_png(0, &r)?, "Missing pencil annotation");
    let key = loaded
        .text_runs()?
        .iter()
        .find(|r| r.original == "Quarterly Report")
        .context("PDF text missing")?
        .key;
    loaded.apply_text([(key, "Annual Review".to_owned())].into(), &r)?;
    loaded.project.move_page(1);
    let draft = root.join("revised.justrite");
    fs::write(&draft, loaded.save_copy()?)?;
    let mut revised = File::open(root, &draft)?;
    ensure!(
        revised.project.pages[1].len() == 1 && revised.project.pages[0].is_empty(),
        "Ink order incorrect"
    );
    let changed = root.join("revised.pdf");
    fs::write(&changed, revised.export("pdf", &r)?)?;
    let text = check_page(root, "revised.pdf", 2)?;
    ensure!(
        text.contains("Annual Review") && !text.contains("Quarterly Report"),
        "PDF text edit or order lost"
    );
    ensure!(fs::read(src)? == original, "Source PDF changed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symbol_and_document_round_trip() -> Result<()> {
        diagnostics()
    }
    #[test]
    fn exact_rgb_is_independent_of_theme_and_old_drafts_still_open() -> Result<()> {
        let mut pen = pencil();
        for value in [0, 0xffffff, drawing::INK, RED, 0x12cfaf] {
            pen.color = value;
            let items = std::slice::from_ref(&pen);
            for dark in [false, true] {
                let svg = drawing::svg(items, drawing::bounds(items), dark, false);
                assert!(svg.contains(&format!("#{value:06x}")));
            }
        }
        let mut old = serde_json::to_value(&pen)?;
        old.as_object_mut().unwrap().remove("exact_color");
        assert!(!serde_json::from_value::<Item>(old)?.exact_color);
        Ok(())
    }
    #[test]
    fn connectors_follow_nodes_and_escape_labels() {
        let mut a = Item::new(1, "Server", pos2(0., 0.), pos2(60., 50.), RED);
        a.label = "A & B <left>".into();
        let b = Item::new(2, "Client", pos2(240., 0.), pos2(300., 50.), RED);
        let mut arrow = Item::new(3, "Arrow", a.a, b.b, RED);
        arrow.from = 1;
        arrow.to = 2;
        let mut scene = vec![a, b, arrow];
        let (from, to) = scene[2].endpoints(&scene);
        assert_eq!((from, to), (pos2(65., 25.), pos2(235., 25.)));
        scene[1].translate(egui::vec2(0., 60.));
        assert_ne!((from, to), scene[2].endpoints(&scene));
        let svg = drawing::svg(&scene, drawing::bounds(&scene), true, false);
        assert!(svg.contains("A &amp; B &lt;left&gt;"));
        roxmltree::Document::parse(&svg).unwrap();
    }
    #[test]
    fn native_templates_and_connector_styles_render() -> Result<()> {
        let renderer = Renderer::new();
        for name in ["brainstorm", "wireframe", "kanban", "retro", "architecture"] {
            let items = drawing::template(name);
            assert!(!items.is_empty());
            let art = renderer.raster(
                &drawing::svg(&items, drawing::bounds(&items), true, false),
                800,
                480,
            )?;
            assert!(art.pixels().iter().any(|p| p.alpha() > 0));
        }
        for kind in drawing::CONNECTORS {
            let arrow = Item::new(1, kind, pos2(0., 0.), pos2(126., 70.), RED);
            assert!(arrow.line());
            let items = [arrow];
            let art = renderer.raster(
                &drawing::svg(&items, drawing::bounds(&items), false, false),
                200,
                152,
            )?;
            assert!(art.pixels().iter().any(|p| p.alpha() > 0));
        }
        Ok(())
    }
    #[test]
    fn invalid_editable_files_are_rejected_before_saving() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let src = root.join("invalid.justrite");
        fs::write(
            &src,
            br#"{"title":"bad","kind":"board","page":5,"pages":[[]],"sizes":[[42,42]]}"#,
        )?;
        assert!(File::open(root, &src).is_err());
        assert!(super::super::library::entries(root, false)?.is_empty());
        Ok(())
    }
    #[test]
    fn redactions_remove_text_from_export_only() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let src = root.join("test.pdf");
        fs::write(&src, pdf::sample("Quarterly report.pdf")?)?;
        let mut doc = File::open(root, &src)?;
        doc.project.pages[0].push(Item::new(1, "Redact", pos2(0., 0.), pos2(980., 330.), RED));
        fs::write(
            root.join("redacted.pdf"),
            doc.export("pdf", &Renderer::new())?,
        )?;
        tools::run(root, "pdftotext", &["redacted.pdf", "words.txt"])?;
        assert!(
            fs::read_to_string(root.join("words.txt"))?
                .trim()
                .is_empty()
        );
        assert_eq!(fs::read(doc.source())?, fs::read(src)?);
        Ok(())
    }
}
