//! The library owns only UUID-named directories created by the native editor.
//! A move between the library and Trash keeps all pages, previews and sources together.
use super::{
    drawing::{self, Renderer},
    files::{self, Project},
};
use anyhow::{Context, Result, ensure};
use egui::{Pos2, Rect};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: Uuid,
    pub title: String,
    pub kind: &'static str,
    pub modified: SystemTime,
    pub starred: bool,
    pub trashed: bool,
}

fn ordinary(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        } // includes junctions
    }
    !meta.is_symlink()
}
fn folder(root: &Path, trash: bool) -> Result<PathBuf> {
    if !trash {
        return Ok(root.into());
    }
    let path = root.join("Trash");
    if !path.try_exists()? {
        fs::create_dir(&path)?;
    }
    ensure!(ordinary(&path) && path.is_dir(), "Invalid Trash location");
    Ok(path)
}

pub fn entries(root: &Path, trash: bool) -> Result<Vec<Entry>> {
    let mut all = vec![];
    for item in fs::read_dir(folder(root, trash)?)?.flatten() {
        let dir = item.path();
        let Ok(id) = Uuid::parse_str(&item.file_name().to_string_lossy()) else {
            continue;
        };
        if item.file_name() != id.to_string().as_str() || !ordinary(&dir) {
            continue;
        }
        let path = dir.join("project.json");
        if !ordinary(&path) || !path.is_file() {
            continue;
        }
        let kind = if dir.join("original.pdf").is_file() {
            "PDF"
        } else if dir.join("original.pptx").is_file() {
            "Presentation"
        } else {
            "Board"
        };
        let modified = path.metadata()?.modified()?;
        let title = fs::read_to_string(dir.join("title.txt")).unwrap_or_else(|_| "Untitled".into());
        all.push(Entry {
            id,
            title,
            kind,
            modified,
            starred: dir.join("starred").is_file(),
            trashed: trash,
        });
    }
    all.sort_by_key(|p| std::cmp::Reverse(p.modified));
    Ok(all)
}
impl Entry {
    fn dir(&self, root: &Path) -> Result<PathBuf> {
        let dir = folder(root, self.trashed)?.join(self.id.to_string());
        let path = dir.join("project.json");
        ensure!(
            ordinary(&dir) && ordinary(&path) && path.is_file(),
            "This project is no longer available"
        );
        Ok(dir)
    }
    pub fn path(&self, root: &Path) -> Result<PathBuf> {
        ensure!(!self.trashed, "Restore this project before opening it");
        Ok(self.dir(root)?.join("project.json"))
    }
    pub fn toggle_star(&self, root: &Path) -> Result<()> {
        let star = self.dir(root)?.join("starred");
        if self.starred {
            fs::remove_file(star)?
        } else {
            files::atomic(&star, b"")?
        }
        Ok(())
    }
    pub fn move_to(&self, root: &Path, trash: bool) -> Result<()> {
        ensure!(trash != self.trashed, "Project is already there");
        let from = self.dir(root)?;
        let to = folder(root, trash)?.join(self.id.to_string());
        ensure!(!to.try_exists()?, "A project with this ID already exists");
        fs::rename(from, to)
            .context("Could not move the project. Close any other open copy and try again.")
    }
    pub fn erase(&self, root: &Path) -> Result<()> {
        ensure!(
            self.trashed,
            "Only projects in Trash can be deleted permanently"
        );
        fs::remove_dir_all(self.dir(root)?).context("Could not permanently delete this project")
    }
    pub fn age(&self) -> String {
        let duration = self.modified.elapsed().unwrap_or_default().as_secs();
        match duration {
            0..=59 => "Just now".into(),
            60..=3599 => format!("{} min ago", duration / 60),
            3600..=86399 => format!("{} h ago", duration / 3600),
            86400..=172799 => "Yesterday".into(),
            _ => format!("{} days ago", duration / 86400),
        }
    }
}

pub const TEMPLATES: [(&str, &str); 5] = [
    ("architecture", "Service architecture"),
    ("brainstorm", "Product brainstorm"),
    ("wireframe", "App wireframes"),
    ("kanban", "Kanban board"),
    ("retro", "Retrospective"),
];

// Read only the last viewed page and its cached document image. Previews
// never open a new draft or run a converter, even for an older version.
pub fn preview(path: &Path, r: &Renderer) -> Result<egui::ColorImage> {
    let meta = fs::metadata(path)?;
    ensure!(meta.len() < 64 * 1024 * 1024, "Preview too large");
    let data: Project = serde_json::from_slice(&fs::read(path)?)?;
    let page = data.page;
    let items = data.pages.get(page).context("Missing page")?;
    if data.kind == "board" {
        return board_preview(items, r);
    }
    let size = *data.sizes.get(page).context("Missing page size")?;
    let cached = path.with_file_name(format!("render-{page}.png"));
    let mut image = image::open(cached)?.thumbnail(560, 320).into_rgba8();
    let svg = drawing::svg(
        items,
        Rect::from_min_size(Pos2::ZERO, size.into()),
        false,
        false,
    );
    let layer = r.raster(&svg, image.width(), image.height())?;
    for (out, over) in image.pixels_mut().zip(layer.pixels()) {
        let inv = 255 - over.alpha() as u16;
        for (value, add) in out.0[..3]
            .iter_mut()
            .zip([over.red(), over.green(), over.blue()])
        {
            *value = add.saturating_add((*value as u16 * inv / 255) as u8);
        }
    }
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as _, image.height() as _],
        image.as_raw(),
    ))
}

pub fn board_preview(items: &[drawing::Item], r: &Renderer) -> Result<egui::ColorImage> {
    let area = drawing::bounds(items);
    let scale = (580. / area.width()).min(320. / area.height());
    let png = r.raster(
        &drawing::svg(items, area, false, false),
        (area.width() * scale).max(1.) as u32,
        (area.height() * scale).max(1.) as u32,
    )?;
    Ok(egui::ColorImage::from_rgba_premultiplied(
        [png.width() as _, png.height() as _],
        png.data(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::files::File;

    #[test]
    fn trash_restore_and_permanently_remove_only_the_selected_draft() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let src = root.join("external.pptx");
        let bytes = include_bytes!("../../tests/fixtures/annotation.pptx");
        fs::write(&src, bytes)?;
        let mut opened = File::open(root, &src)?;
        let project = entries(root, false)?.remove(0);
        let mut other = File::blank(root, false);
        other.save()?;
        project.toggle_star(root)?;
        assert!(project.erase(root).is_err());
        project.move_to(root, true)?;
        assert!(opened.save().is_err());
        assert_eq!(entries(root, false)?.len(), 1);
        let item = entries(root, true)?.remove(0);
        assert!(item.starred && item.path(root).is_err());
        item.move_to(root, false)?;
        assert_eq!(fs::read(opened.source())?, bytes);
        assert!(item.erase(root).is_err());
        project.move_to(root, true)?;
        item.erase(root)?;
        assert!(entries(root, true)?.is_empty());
        assert!(other.dir.join("project.json").is_file());
        assert_eq!(fs::read(src)?, bytes);
        Ok(())
    }
    #[test]
    fn ignore_foreign_directories_and_links() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let extra = root.join("my-documents");
        fs::create_dir(&extra)?;
        fs::write(extra.join("project.json"), b"{}")?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&extra, root.join(Uuid::new_v4().to_string()))?;
        assert!(entries(root, false)?.is_empty());
        Ok(())
    }
}
