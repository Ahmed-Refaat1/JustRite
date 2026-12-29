//! Only GitHub's release API supplies versions and checksums. Never run a
//! command from release notes or construct a download URL from arbitrary text.
use super::{Studio, files::atomic};
use anyhow::{Context, Result, bail, ensure};
use semver::Version;
use serde::Deserialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};
const REPO: &str = "Ahmed-Refaat1/JustRite";
const SETUP: &str = "JustRite-Setup-x64.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_FILE: u64 = 160 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}
#[derive(Debug, Clone)]
struct Build {
    version: Version,
    hash: Option<String>,
    asset: bool,
}
impl Build {
    fn url(&self) -> String {
        if self.asset {
            format!(
                "https://github.com/{REPO}/releases/download/v{}/{SETUP}",
                self.version
            )
        } else {
            format!(
                "https://raw.githubusercontent.com/{REPO}/refs/heads/windows-v{}/{SETUP}",
                self.version
            )
        }
    }
}
fn digest(s: &str) -> Option<String> {
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}
fn latest(data: &[u8]) -> Result<Build> {
    let releases: Vec<Release> = serde_json::from_slice(data)?;
    releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.strip_prefix('v')?).ok()?;
            if !version.build.is_empty() {
                return None;
            }
            let asset = r.assets.iter().find(|a| a.name == SETUP);
            let hash = asset
                .and_then(|a| a.digest.as_deref()?.strip_prefix("sha256:"))
                .and_then(digest)
                .or_else(|| {
                    r.body.as_deref()?.lines().find_map(|line| {
                        digest(line.strip_prefix("JustRite-Setup-x64.exe SHA256 ")?.trim())
                    })
                });
            Some(Build {
                version,
                hash,
                asset: asset.is_some(),
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version))
        .context("No numbered Windows releases were found on GitHub.")
}
fn client(seconds: u64) -> ureq::Agent {
    // Use the system's trusted roots with rustls verification. No private
    // certificates are bundled with the application.
    let store = rustls_native_certs::load_native_certs();
    let mut tls = ureq::tls::TlsConfig::builder();
    if !store.certs.is_empty() {
        let roots = store
            .certs
            .iter()
            .map(|der| ureq::tls::Certificate::from_der(der.as_ref()).to_owned());
        tls = tls.root_certs(ureq::tls::RootCerts::from(roots));
    }
    let tls = tls.build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent(concat!("JustRite/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .into()
}
fn check() -> Result<Build> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    let mut response = client(18)
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("Could not reach GitHub releases")?;
    let data = response
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_vec()?;
    latest(&data)
}
pub fn check_report() -> Result<String> {
    let build = check()?;
    Ok(format!(
        "Installed {CURRENT}. Newest GitHub release {}. Installer checksum available: {}",
        build.version,
        build.hash.is_some()
    ))
}
fn stream_verified(
    mut source: impl Read,
    mut output: impl Write,
    expected: &str,
    progress: &AtomicU64,
) -> Result<()> {
    let mut buffer = [0_u8; 64 * 1024];
    let mut sha = openssl::sha::Sha256::new();
    let mut size = 0;
    let mut header = vec![];
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        let data = &buffer[..n];
        size += n as u64;
        ensure!(
            size <= MAX_FILE,
            "The installer exceeds the allowed download size."
        );
        if header.len() < 2 {
            header.extend(data.iter().take(2 - header.len()).copied());
        }
        sha.update(data);
        output.write_all(data)?;
        progress.store(size, Ordering::Relaxed);
    }
    ensure!(
        header == b"MZ",
        "GitHub did not return a Windows executable."
    );
    let hash = sha
        .finish()
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect::<String>();
    ensure!(
        hash == expected,
        "The installer checksum did not match the release. The file was discarded."
    );
    output.flush()?;
    Ok(())
}
fn download(build: &Build, progress: &AtomicU64) -> Result<tempfile::TempPath> {
    let hash = build
        .hash
        .as_deref()
        .context("This release has no approved installer checksum.")?;
    let response = client(360)
        .get(build.url())
        .call()
        .context("Could not download the installer")?;
    ensure!(response.status() == 200, "Unexpected download response");
    let mut tmp = tempfile::Builder::new()
        .prefix("JustRite-Setup-")
        .suffix(".exe")
        .tempfile()?;
    stream_verified(response.into_body().into_reader(), &mut tmp, hash, progress)?;
    tmp.as_file().sync_all()?;
    Ok(tmp.into_temp_path())
}
enum State {
    Idle,
    Checking,
    Current,
    Offered(Build),
    Downloading,
    Ready(Build, tempfile::TempPath),
    Failed(String),
}
pub struct Updater {
    state: State,
    worker: Option<mpsc::Receiver<Result<State>>>,
    progress: Arc<AtomicU64>,
    auto: bool,
    root: PathBuf,
}
impl Updater {
    pub fn new(root: &Path, ctx: &egui::Context) -> Self {
        let mut s = Self {
            state: State::Idle,
            worker: None,
            progress: Arc::default(),
            auto: !root.join("no-startup-check").is_file(),
            root: root.to_owned(),
        };
        let last = fs::metadata(root.join("last-update-check"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok());
        if s.auto && last.is_none_or(|v| v >= Duration::from_secs(86400)) {
            s.start(ctx);
        }
        s
    }
    fn background(
        &mut self,
        ctx: &egui::Context,
        job: impl FnOnce() -> Result<State> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }
    fn start(&mut self, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        self.state = State::Checking;
        let _ = atomic(&self.root.join("last-update-check"), b"");
        self.background(ctx, || {
            let next = check()?;
            Ok(if next.version > Version::parse(CURRENT)? {
                State::Offered(next)
            } else {
                State::Current
            })
        });
    }
    pub fn available(&self) -> bool {
        matches!(self.state, State::Offered(_) | State::Ready(..))
    }
    pub fn poll(&mut self) -> Option<String> {
        let rx = self.worker.as_ref()?;
        let out = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err(anyhow::anyhow!("Update check interrupted.")),
        };
        self.worker = None;
        self.state = out.unwrap_or_else(|e| State::Failed(format!("{e:#}")));
        match &self.state {
            State::Offered(b) => Some(format!("JustRite {} is available in Updates", b.version)),
            State::Ready(..) => Some("Update verified. Open Updates to install.".into()),
            _ => None,
        }
    }
    fn launch(&mut self) -> Result<()> {
        let State::Ready(build, tmp) = &self.state else {
            bail!("Download the update first")
        };
        ensure!(
            build.version > Version::parse(CURRENT)?,
            "Already up to date"
        );
        let path: &Path = tmp;
        stream_verified(
            fs::File::open(path)?,
            std::io::sink(),
            build.hash.as_deref().context("Missing checksum")?,
            &self.progress,
        )?;
        ensure!(
            cfg!(windows),
            "Use the downloaded Windows setup on Windows 10 or 11."
        );
        std::process::Command::new(path)
            .spawn()
            .context("Windows could not start setup")?;
        if let State::Ready(_, tmp) = std::mem::replace(&mut self.state, State::Idle) {
            let _ = tmp.keep();
        }
        Ok(())
    }
}
impl Studio {
    pub(super) fn update_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let updater = &mut self.updater;
        let ctx = ui.ctx().clone();
        ui.label(
            egui::RichText::new(format!("JustRite {CURRENT}   ·   Windows x64"))
                .strong()
                .size(16.),
        );
        ui.label("GitHub releases from Ahmed-Refaat1/JustRite, including previews. Your documents stay on this PC.");
        ui.separator();
        if ui
            .checkbox(&mut updater.auto, "Check at startup once a day")
            .changed()
        {
            let path = updater.root.join("no-startup-check");
            let result = if updater.auto {
                fs::remove_file(path).map_err(Into::into)
            } else {
                atomic(&path, b"")
            };
            if let Err(err) = result {
                updater.auto = !updater.auto;
                updater.state = State::Failed(err.to_string());
            }
        }
        match &updater.state {
            State::Idle => {}
            State::Checking => {
                ui.horizontal(|u| {
                    u.spinner();
                    u.label("Checking GitHub…");
                });
            }
            State::Current => {
                ui.label("You have the latest version.");
            }
            State::Failed(reason) => {
                ui.colored_label(egui::Color32::from_rgb(231, 100, 96), reason);
            }
            State::Offered(b) => {
                ui.label(format!("JustRite {} is available.", b.version));
                if b.hash.is_some() {
                    if ui.button("Download and verify update").clicked() {
                        let build = b.clone();
                        let progress = updater.progress.clone();
                        progress.store(0, Ordering::Relaxed);
                        updater.state = State::Downloading;
                        updater.background(&ctx, move || {
                            let tmp = download(&build, &progress)?;
                            Ok(State::Ready(build, tmp))
                        });
                    }
                } else {
                    ui.label("The release has no installer checksum. Automatic installation is disabled for this version.");
                }
            }
            State::Downloading => {
                ui.label(format!(
                    "Downloading… {:.1} MB",
                    updater.progress.load(Ordering::Relaxed) as f32 / 1_000_000.
                ));
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            State::Ready(build, _) => {
                ui.label(format!(
                    "Version {} passed its SHA-256 check.",
                    build.version
                ));
                ui.label("JustRite will save your draft, open Windows setup and close. Confirm the folder in setup. Portable users can install a separate copy.");
                if ui.button("Install update and close JustRite").clicked() {
                    if self.dirty.is_some() && !self.save() {
                        return false;
                    }
                    match self.updater.launch() {
                        Ok(()) => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            return true;
                        }
                        Err(e) => self.updater.state = State::Failed(format!("{e:#}")),
                    }
                }
            }
        }
        ui.separator();
        ui.horizontal(|u| {
            if self.updater.worker.is_none() && u.button("Check for updates").clicked() {
                self.updater.start(&ctx);
            }
            u.hyperlink_to(
                "Release notes",
                format!("https://github.com/{REPO}/releases"),
            );
        });
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_are_numeric_and_drafts_are_never_offered() -> Result<()> {
        let hash = "b".repeat(64);
        let data = serde_json::json!([
            {"tag_name":"v0.9.9", "draft":false},
            {"tag_name":"v2.0.0","draft":true},
            {"tag_name":"v1.2.0/bad","draft":false},
            {"tag_name":"v0.10.2","draft":false,"prerelease":true,
            "body":format!("JustRite-Setup-x64.exe SHA256 {hash}\r\nMore")}
        ]);
        let build = latest(&serde_json::to_vec(&data)?)?;
        assert_eq!(build.version, Version::new(0, 10, 2));
        assert_eq!(build.hash.as_ref(), Some(&hash));
        assert_eq!(
            build.url(),
            "https://raw.githubusercontent.com/Ahmed-Refaat1/JustRite/refs/heads/windows-v0.10.2/JustRite-Setup-x64.exe"
        );
        Ok(())
    }
    #[test]
    fn asset_and_checksum_must_match_the_expected_name() -> Result<()> {
        let data = serde_json::json!([{"tag_name":"v0.5.0","draft":false,
            "assets":[{"name":SETUP,"digest":format!("sha256:{}","a".repeat(64)),"browser_download_url":"https://invalid.example/untrusted"}]}]);
        let build = latest(&serde_json::to_vec(&data)?)?;
        assert!(build.hash.is_some());
        assert_eq!(
            build.url(),
            "https://github.com/Ahmed-Refaat1/JustRite/releases/download/v0.5.0/JustRite-Setup-x64.exe"
        );
        let unsigned=latest(br#"[{"tag_name":"v0.9.1","draft":false,"body":"JustRite-Setup-x64.exe SHA256 wrong"}]"#)?;
        assert!(download(&unsigned, &AtomicU64::new(0)).is_err());
        Ok(())
    }
    #[test]
    fn checksum_blocks_incomplete_or_invalid_downloads() -> Result<()> {
        let data = b"MZ test placeholder";
        let hash = openssl::sha::sha256(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let bytes = AtomicU64::new(0);
        let mut output = vec![];
        stream_verified(&data[..], &mut output, &hash, &bytes)?;
        assert_eq!(output, data);
        assert_eq!(bytes.load(Ordering::Relaxed), data.len() as u64);
        assert!(stream_verified(&data[..4], std::io::sink(), &hash, &bytes).is_err());
        assert!(stream_verified(&b"page"[..], std::io::sink(), &hash, &bytes).is_err());
        Ok(())
    }
    #[test]
    #[ignore = "downloads and checks the latest live installer without running it"]
    fn published_installer() -> Result<()> {
        let build = check()?;
        let bytes = AtomicU64::new(0);
        let file = download(&build, &bytes)?;
        assert!(bytes.load(Ordering::Relaxed) > 1024);
        assert_eq!(file.metadata()?.len(), bytes.load(Ordering::Relaxed));
        println!(
            "Verified {} bytes from {}",
            bytes.load(Ordering::Relaxed),
            build.url()
        );
        Ok(())
    }
}
