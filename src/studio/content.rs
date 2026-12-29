//! Native document edits live in the draft, keyed by original page and
//! text operation. Reordering never moves edits away from their source page.
use super::{drawing::esc, files::Project};
use anyhow::{Context, Result, ensure};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, content::Content};
use std::{collections::BTreeMap, path::Path};

pub type Changes = BTreeMap<usize, String>;
pub type Edits = BTreeMap<usize, Changes>;
#[derive(Clone, Debug)]
pub struct Run {
    pub key: usize,
    pub original: String,
}

impl Project {
    pub fn source_index(&self, index: usize) -> usize {
        self.order.get(index).copied().unwrap_or(index)
    }
    pub fn validate_edits(&self) -> Result<()> {
        let count = self.pages.len();
        let mut seen = vec![false; count];
        ensure!(
            self.order.is_empty() || self.order.len() == count,
            "Invalid page order"
        );
        for &i in &self.order {
            ensure!(i < count && !seen[i], "Invalid page order");
            seen[i] = true;
        }
        ensure!(
            self.edits.iter().all(|(&p, changes)| p < count
                && changes
                    .values()
                    .all(|v| v.len() <= 65_536 && !v.chars().any(char::is_control))),
            "Invalid document edits"
        );
        Ok(())
    }
    pub fn move_page(&mut self, to: usize) {
        let from = self.page;
        if from == to || to >= self.pages.len() {
            return;
        }
        if self.order.is_empty() {
            self.order = (0..self.pages.len()).collect();
        }
        let id = self.order.remove(from);
        self.order.insert(to, id);
        let ink = self.pages.remove(from);
        self.pages.insert(to, ink);
        let size = self.sizes.remove(from);
        self.sizes.insert(to, size);
        self.page = to;
    }
    pub fn preview_name(&self, index: usize) -> String {
        let src = self.source_index(index);
        if let Some(changes) = self.edits.get(&src) {
            let hash = openssl::sha::sha256(&serde_json::to_vec(changes).unwrap_or_default());
            let id = u64::from_be_bytes(hash[..8].try_into().unwrap());
            format!("render-{src}-{id:016x}.png")
        } else {
            format!("render-{src}.png")
        }
    }
}

// Replace the text within <a:t>, leaving shape transforms and run styling intact.
pub fn slide_runs(source: &str, changes: Option<&Changes>) -> Result<(Vec<Run>, String)> {
    let xml = roxmltree::Document::parse(source)?;
    let mut runs = vec![];
    let mut replacements = vec![];
    for (key, node) in xml
        .descendants()
        .filter(|n| n.has_tag_name(("http://schemas.openxmlformats.org/drawingml/2006/main", "t")))
        .enumerate()
    {
        let Some(text) = node.first_child().filter(|n| n.is_text()) else {
            continue;
        };
        let original = text.text().unwrap_or_default().to_owned();
        if let Some(new) = changes.and_then(|map| map.get(&key)) {
            replacements.push((text.range(), esc(new)));
        }
        if !original.trim().is_empty() {
            runs.push(Run { key, original });
        }
    }
    ensure!(
        changes.map_or(0, Changes::len) == replacements.len(),
        "Slide text has changed since the draft was saved"
    );
    let mut out = source.to_owned();
    for (span, text) in replacements.into_iter().rev() {
        out.replace_range(span, &text);
    }
    Ok((runs, out))
}
pub fn slide_order(source: &str, order: &[usize]) -> Result<String> {
    let xml = roxmltree::Document::parse(source)?;
    let entries: Vec<_> = xml
        .descendants()
        .filter(|node| {
            node.tag_name().name() == "sldId"
                && node
                    .parent()
                    .is_some_and(|p| p.tag_name().name() == "sldIdLst")
        })
        .map(|n| n.range())
        .collect();
    ensure!(
        order.len() == entries.len(),
        "Slide order no longer matches the deck"
    );
    let mut data = source.to_owned();
    for (span, &index) in entries.iter().zip(order).rev() {
        let other = entries.get(index).context("Missing slide")?;
        data.replace_range(span.clone(), &source[other.clone()]);
    }
    Ok(data)
}

fn text_bytes(o: &Object) -> Option<Vec<u8>> {
    match o {
        Object::String(bytes, _) => Some(bytes.clone()),
        Object::Array(parts) => Some(
            parts
                .iter()
                .filter_map(|o| o.as_str().ok())
                .flatten()
                .copied()
                .collect(),
        ),
        _ => None,
    }
}
/// Read page text operators with the active font. Always use a new content
/// stream so edits on one page cannot mutate a shared stream on another page.
pub fn pdf_runs(doc: &mut Document, page: ObjectId, edits: Option<&Changes>) -> Result<Vec<Run>> {
    let mut content = Content::decode(&doc.get_page_content(page)?)?;
    let fonts = doc.get_page_fonts(page)?;
    let encodings: BTreeMap<_, _> = fonts
        .iter()
        .filter_map(|(name, font)| {
            if font.get(b"Encoding").is_ok_and(|v| v.as_name().is_err()) && !font.has(b"ToUnicode")
            {
                return None;
            }
            font.get_font_encoding(doc)
                .ok()
                .map(|enc| (name.clone(), enc))
        })
        .collect();
    let mut current = None;
    let mut stack = Vec::new();
    let mut runs = vec![];
    let mut replaced = 0;
    for (key, op) in content.operations.iter_mut().enumerate() {
        match op.operator.as_str() {
            "q" => stack.push(current),
            "Q" => current = stack.pop().flatten(),
            "Tf" => {
                current = op
                    .operands
                    .first()
                    .and_then(|o| o.as_name().ok())
                    .and_then(|name| encodings.get(name))
            }
            "Tj" | "TJ" | "'" | "\"" => {
                let Some(enc) = current else {
                    continue;
                };
                let Some(value) = op.operands.last_mut() else {
                    continue;
                };
                let Some(bytes) = text_bytes(value) else {
                    continue;
                };
                let Ok(text) = Document::decode_text(enc, &bytes) else {
                    continue;
                };
                if text.trim().is_empty()
                    || text.contains('\u{fffd}')
                    || text.chars().any(char::is_control)
                {
                    continue;
                }
                if let Some(new) = edits.and_then(|m| m.get(&key)) {
                    ensure!(
                        new.len() <= 4096 && !new.chars().any(char::is_control),
                        "Use a single short line of PDF text"
                    );
                    let encoded = Document::encode_text(enc, new);
                    ensure!(
                        Document::decode_text(enc, &encoded)? == *new,
                        "This PDF font cannot display all of those characters. Choose another replacement or use the Text tool."
                    );
                    let string = Object::String(encoded, lopdf::StringFormat::Hexadecimal);
                    *value = if op.operator == "TJ" {
                        Object::Array(vec![string])
                    } else {
                        string
                    };
                    replaced += 1;
                }
                runs.push(Run {
                    key,
                    original: text,
                });
            }
            _ => {}
        }
    }
    if let Some(changes) = edits {
        ensure!(
            changes.len() == replaced,
            "One or more PDF text runs are no longer editable"
        );
        ensure!(
            !content.operations.iter().any(|op| op.operator == "BI"),
            "This page includes an inline image. Use the Text tool to add a new label."
        );
        let stream = doc.add_object(Stream::new(Dictionary::new(), content.encode()?));
        doc.get_dictionary_mut(page)?.set("Contents", stream);
    }
    Ok(runs)
}
pub fn pdf_document(path: &Path, edits: &Edits, order: &[usize]) -> Result<Document> {
    let mut doc = crate::pdf::load(path)?;
    let pages: Vec<_> = doc.get_pages().into_values().collect();
    for (&index, changes) in edits {
        pdf_runs(
            &mut doc,
            *pages.get(index).context("Page missing")?,
            Some(changes),
        )?;
    }
    if !order.is_empty() {
        ensure!(order.len() == pages.len(), "Page count changed");
        let parent = doc.catalog()?.get(b"Pages")?.as_reference()?;
        let mut kids = vec![];
        // Materialize inherited properties before flattening a nested page tree.
        for &index in order {
            let id = *pages.get(index).context("Page missing")?;
            for key in [b"Resources".as_slice(), b"MediaBox", b"CropBox", b"Rotate"] {
                if !doc.get_dictionary(id)?.has(key)
                    && let Some(value) = crate::pdf::inherit(&doc, id, key).cloned()
                {
                    doc.get_dictionary_mut(id)?.set(key, value);
                }
            }
            kids.push(Object::Reference(id));
        }
        for id in &pages {
            doc.get_dictionary_mut(*id)?.set("Parent", parent);
        }
        let root = doc.get_dictionary_mut(parent)?;
        root.set("Kids", kids);
        root.set("Count", pages.len() as i64);
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::files::File;
    #[test]
    fn reject_repeated_and_invalid_page_indices() {
        let mut p = File::blank(Path::new("."), false).project;
        p.sizes.push([100., 100.]);
        p.pages.push(vec![]);
        p.order = vec![1, 0];
        assert!(p.validate_edits().is_ok());
        p.order = vec![0, 0];
        assert!(p.validate_edits().is_err());
        p.order = vec![2, 0];
        assert!(p.validate_edits().is_err());
        p.order.clear();
        p.edits.insert(10, Changes::new());
        assert!(p.validate_edits().is_err());
    }
    #[test]
    fn pdf_changes_leave_unrelated_runs_and_pages_intact() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("sample.pdf");
        std::fs::write(&path, crate::pdf::sample("Quarterly")?)?;
        let mut d = crate::pdf::load(&path)?;
        let page = d.get_pages()[&1];
        let runs = pdf_runs(&mut d, page, None)?;
        let key = runs
            .iter()
            .find(|r| r.original == "Quarterly Report")
            .unwrap()
            .key;
        let before = d.get_page_content(page)?;
        let unsupported = Changes::from([(key, "🌊".into())]);
        assert!(pdf_runs(&mut d, page, Some(&unsupported)).is_err());
        assert_eq!(before, d.get_page_content(page)?);
        pdf_runs(
            &mut d,
            page,
            Some(&Changes::from([(key, "Results".into())])),
        )?;
        let text = d.extract_text(&[1])?;
        assert!(
            text.contains("Results")
                && text.contains("Acme Labs")
                && !text.contains("Quarterly Report")
        );
        Ok(())
    }
}
