#![cfg_attr(windows, windows_subsystem = "windows")]
mod pdf;
mod signature;
mod studio;
mod tools;

fn main() {
    let file = std::env::args_os()
        .skip(1)
        .find(|arg| !cfg!(target_os = "macos") || !arg.to_string_lossy().starts_with("-psn_"))
        .map(std::path::PathBuf::from);
    if file.as_deref() == Some(std::path::Path::new("--check-updates")) {
        let result = studio::check_report();
        let msg = match &result {
            Ok(v) => v.clone(),
            Err(e) => format!("Update check failed. {e:#}"),
        };
        #[cfg(windows)]
        let _ = std::fs::write(std::env::temp_dir().join("JustRite-update-check.txt"), &msg);
        println!("{msg}");
        std::process::exit(if result.is_ok() { 0 } else { 1 })
    }
    if file.as_deref() == Some(std::path::Path::new("--self-test")) {
        let res = studio::diagnostics();
        let msg = match &res {
            Ok(()) => concat!(
                "PASS - Trash and restore, custom ink, board symbols, PDF and PPTX ",
                "text edits, reordering, annotations and editable drafts"
            )
            .to_owned(),
            Err(e) => format!("FAIL - {e:#}"),
        };
        #[cfg(windows)]
        let _ = std::fs::write(std::env::temp_dir().join("JustRite-diagnostics.txt"), &msg);
        println!("{msg}");
        std::process::exit(if res.is_ok() { 0 } else { 1 })
    }
    // Resolve paths before a PDF helper switches to its private working directory.
    let file = file.map(|p| std::path::absolute(&p).unwrap_or(p));
    let img = image::load_from_memory(include_bytes!("../desktop/justrite.png"))
        .unwrap()
        .into_rgba8();
    let icon = egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    };
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("JustRite")
        .with_inner_size([1320., 840.])
        .with_min_inner_size([820., 570.])
        .with_icon(icon)
        .with_drag_and_drop(true);
    let opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "JustRite",
        opts,
        Box::new(move |cc| Ok(Box::new(studio::Studio::new(&cc.egui_ctx, file)?))),
    ) {
        rfd::MessageDialog::new()
            .set_title("JustRite")
            .set_level(rfd::MessageLevel::Error)
            .set_description(format!("Could not open the app. {e}"))
            .show();
    }
}
