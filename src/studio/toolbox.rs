use super::files::atomic;
use crate::tools::Job;
use anyhow::{Context, Result, ensure};
use egui::{Color32, RichText, Ui};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};
type Worker = mpsc::Receiver<Result<(String, Vec<u8>)>>;
pub struct Toolbox {
    catalog: Vec<Value>,
    query: String,
    choice: usize,
    fields: Value,
    files: Vec<PathBuf>,
    batch: bool,
    steps: Vec<Value>,
    worker: Option<Worker>,
    status: String,
}
impl Default for Toolbox {
    fn default() -> Self {
        Self {
            catalog: serde_json::from_str(include_str!("catalog.json")).unwrap(),
            query: String::new(),
            choice: 0,
            fields: json!({}),
            files: vec![],
            batch: false,
            steps: vec![],
            worker: None,
            status: String::new(),
        }
    }
}
fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
impl Toolbox {
    pub fn ui(&mut self, ui: &mut Ui, source: Option<&Path>) -> Option<String> {
        let mut action = None;
        ui.columns(2, |cols| {
            let u = &mut cols[0];
            u.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search PDF tools")
                    .desired_width(f32::INFINITY),
            );
            u.add_space(8.);
            egui::ScrollArea::vertical()
                .id_salt("catalog")
                .max_height(390.)
                .show(u, |ui| {
                    let mut section = String::new();
                    for (idx, t) in self.catalog.iter().enumerate() {
                        let title = t["title"].as_str().unwrap_or("");
                        let category = t["category"].as_str().unwrap_or("");
                        if !format!("{title} {category}")
                            .to_lowercase()
                            .contains(&self.query.to_lowercase())
                        {
                            continue;
                        }
                        if section != category {
                            section = category.into();
                            ui.add_space(6.);
                            ui.label(
                                RichText::new(category)
                                    .strong()
                                    .color(Color32::from_rgb(95, 137, 250)),
                            );
                            ui.add_space(4.);
                        }
                        if ui.selectable_label(self.choice == idx, title).clicked() {
                            self.choice = idx;
                            self.fields = json!({});
                            self.status.clear();
                            if t["mode"] == "convert" {
                                self.query = "Convert".into();
                            }
                        }
                    }
                });
            let u = &mut cols[1];
            let t = &self.catalog[self.choice];
            u.heading(t["title"].as_str().unwrap_or(""));
            u.label(t["description"].as_str().unwrap_or(""));
            if t["mode"] == "editor" {
                let label = match t["op"].as_str().unwrap_or("") {
                    "redact" => "Redact",
                    "sign" => "Pencil",
                    "edit" => "Edit text",
                    "image" => "Image",
                    "form" => "Text",
                    "highlight" => "Highlight",
                    "organize" => "Organize",
                    _ => "Select",
                };
                if u.button("Open in document editor").clicked() {
                    action = Some(label.into());
                }
                return;
            }
            if t["mode"] == "convert" {
                u.label("Pick a conversion from the list on the left.");
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt("settings")
                .max_height(410.)
                .show(u, |u| {
                    u.add_space(10.);
                    u.horizontal_wrapped(|u| {
                        if u.button("Add files").clicked()
                            && let Some(items) = rfd::FileDialog::new().pick_files()
                        {
                            self.files.extend(items);
                        }
                        if let Some(src) = source
                            && u.button("Use original PDF").clicked()
                        {
                            self.files.push(src.to_owned());
                        }
                        if !self.files.is_empty() && u.button("Clear").clicked() {
                            self.files.clear();
                        }
                    });
                    let mut remove = None;
                    let mut up = None;
                    for (idx, p) in self.files.iter().enumerate() {
                        u.horizontal(|u| {
                            if u.small_button("×").clicked() {
                                remove = Some(idx)
                            }
                            if idx > 0 && u.small_button("↑").clicked() {
                                up = Some(idx)
                            }
                            u.label(filename(p));
                        });
                    }
                    if let Some(k) = remove {
                        self.files.remove(k);
                    }
                    if let Some(k) = up {
                        self.files.swap(k, k - 1);
                    }
                    for f in t["fields"].as_array().unwrap() {
                        let key = f["key"].as_str().unwrap();
                        u.label(f["label"].as_str().unwrap());
                        if self.fields[key].is_null() {
                            self.fields[key] = f["value"].clone();
                        }
                        let data = &mut self.fields[key];
                        if let Some(items) = f["choices"].as_array() {
                            egui::ComboBox::from_id_salt(key)
                                .selected_text(data.as_str().unwrap_or(""))
                                .show_ui(u, |u| {
                                    for opt in items {
                                        u.selectable_value(
                                            data,
                                            opt.clone(),
                                            opt.as_str().unwrap_or(""),
                                        );
                                    }
                                });
                        } else if let Some(mut num) = data.as_f64() {
                            if u.add(egui::DragValue::new(&mut num).speed(0.2)).changed() {
                                *data = if num.fract() == 0. {
                                    json!(num as i64)
                                } else {
                                    json!(num)
                                };
                            }
                        } else {
                            let mut s = data.as_str().unwrap_or("").to_string();
                            let field = if f["kind"] == "textarea" {
                                egui::TextEdit::multiline(&mut s)
                            } else {
                                egui::TextEdit::singleline(&mut s).password(f["kind"] == "password")
                            };
                            if u.add(field).changed() {
                                *data = json!(s);
                            }
                        }
                    }
                    u.checkbox(&mut self.batch, "Process each file separately");
                    let current = json!({"op":t["op"],"options":self.fields});
                    if t["mode"] != "workflow"
                        && self.steps.len() < 16
                        && u.button("+ Add step to workflow").clicked()
                    {
                        self.steps.push(current.clone());
                    }
                    if !self.steps.is_empty() {
                        u.label(
                            self.steps
                                .iter()
                                .filter_map(|s| s["op"].as_str())
                                .collect::<Vec<_>>()
                                .join(" → "),
                        );
                        if u.button("Clear workflow").clicked() {
                            self.steps.clear();
                        }
                    }
                    let busy = self.worker.is_some();
                    let button = if busy {
                        "Working…"
                    } else if !self.steps.is_empty() {
                        "Run workflow"
                    } else {
                        "Process and save as…"
                    };
                    if u.add_enabled(
                        !busy
                            && !self.files.is_empty()
                            && (t["mode"] != "workflow" || !self.steps.is_empty()),
                        egui::Button::new(button),
                    )
                    .clicked()
                    {
                        let files = self.files.clone();
                        let steps = if self.steps.is_empty() {
                            vec![current]
                        } else {
                            self.steps.clone()
                        };
                        let batch = self.batch;
                        let (tx, rx) = mpsc::channel();
                        self.worker = Some(rx);
                        self.status.clear();
                        let ctx = u.ctx().clone();
                        std::thread::spawn(move || {
                            let work = || -> Result<(String, Vec<u8>)> {
                                let mut job = Job::new()?;
                                job.batch = batch;
                                job.steps = serde_json::from_value(json!(steps))?;
                                let mut size = 0;
                                for path in files {
                                    size += path.metadata()?.len();
                                    ensure!(size <= 256 * 1024 * 1024, "Inputs exceed 256 MB");
                                    job.add(&filename(&path), &fs::read(path)?)?;
                                }
                                let result = job.run().context("PDF tool failed")?;
                                Ok((result.name(), result.bytes))
                            };
                            let _ = tx.send(work());
                            ctx.request_repaint();
                        });
                    }
                    if let Some(r) = self.worker.as_ref().and_then(|rx| rx.try_recv().ok()) {
                        self.worker = None;
                        self.status = match r {
                            Ok((name, data)) => {
                                if let Some(f) =
                                    rfd::FileDialog::new().set_file_name(name).save_file()
                                {
                                    match atomic(&f, &data) {
                                        Ok(()) => "Saved".into(),
                                        Err(e) => e.to_string(),
                                    }
                                } else {
                                    "Canceled".into()
                                }
                            }
                            Err(e) => format!("{e:#}"),
                        };
                    }
                    if !self.status.is_empty() {
                        u.label(&self.status);
                    }
                });
        });
        action
    }
}
