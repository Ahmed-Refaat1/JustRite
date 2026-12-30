//! Assemble a relocatable Linux folder or a Universal 2 macOS application.
use super::{Command, Context, File, Path, PathBuf, Result, Write, digest, ensure, env, fs, run};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const APP: &str = "JustRite";

fn resources(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let notes = fs::read_to_string("docs/dependencies.md")?
        .replace(
            "](../",
            &format!("](https://github.com/Ahmed-Refaat1/JustRite/blob/v{VERSION}/"),
        )
        .replace(
            "](windows.md)",
            &format!(
                "](https://github.com/Ahmed-Refaat1/JustRite/blob/v{VERSION}/docs/windows.md)"
            ),
        );
    fs::write(dir.join("dependencies.md"), notes)?;
    let triple = if cfg!(target_os = "macos") {
        "aarch64-apple-darwin".to_string()
    } else {
        format!("{}-unknown-linux-gnu", env::consts::ARCH)
    };
    super::library_notices(dir, &triple)?;
    for name in [
        "desktop/fonts/Inter-LICENSE.txt",
        "desktop/fonts/Caveat-LICENSE.txt",
        "docs/portable.md",
        "docs/Request-routing.justrite",
    ] {
        fs::copy(name, dir.join(Path::new(name).file_name().unwrap()))?;
    }
    Ok(())
}

fn macos(src: &Path, root: &Path, archive: &Path) -> Result<()> {
    ensure!(
        cfg!(target_os = "macos"),
        "Build the Mac app on macOS with Xcode Command Line Tools"
    );
    let app = root.join("JustRite.app");
    let contents = app.join("Contents");
    let data = contents.join("Resources");
    resources(&data)?;
    fs::create_dir_all(contents.join("MacOS"))?;
    let bin = contents.join("MacOS/JustRite");
    run(Command::new("lipo")
        .arg("-create")
        .arg(src.join("aarch64-apple-darwin/release/justrite"))
        .arg(src.join("x86_64-apple-darwin/release/justrite"))
        .arg("-output")
        .arg(&bin))?;
    run(Command::new("lipo")
        .arg(&bin)
        .args(["-verify_arch", "arm64", "x86_64"]))?;
    let deps = String::from_utf8(run(Command::new("otool")
        .args(["-arch", "all", "-L"])
        .arg(&bin))?)?;
    for lib in deps.lines().filter(|s| s.starts_with('\t')) {
        ensure!(
            lib.trim_start().starts_with("/usr/lib/")
                || lib.trim_start().starts_with("/System/Library/"),
            "Unexpected non-system dependency: {lib}"
        );
    }
    let plist = include_str!("../Info.plist").replace("@VERSION@", VERSION);
    fs::write(contents.join("Info.plist"), plist)?;
    run(Command::new("plutil")
        .arg("-lint")
        .arg(contents.join("Info.plist")))?;
    // The ic08 element holds an unmodified 256-pixel PNG.
    let png = include_bytes!("../justrite.png");
    let mut icon = File::create(data.join("JustRite.icns"))?;
    for (kind, len) in [(b"icns", 16), (b"ic08", 8)] {
        icon.write_all(kind)?;
        icon.write_all(&((png.len() + len) as u32).to_be_bytes())?;
    }
    icon.write_all(png)?;
    drop(icon);
    run(Command::new("codesign")
        .args(["--force", "--sign", "-", "--timestamp=none"])
        .arg(&app))?;
    run(Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&app))?;
    run(Command::new("ditto")
        .args(["-c", "-k", "--keepParent", "--norsrc"])
        .arg(&app)
        .arg(archive))?;
    Ok(())
}

// X11 keyboard support is dlopened by winit, so ldd on the executable
// alone cannot detect a missing library. Resolve both from the archive.
fn x11_libraries(dir: &Path) -> Result<()> {
    let staging = env::var_os("JUSTRITE_X11_ROOT").map(PathBuf::from);
    let root = staging.as_deref().unwrap_or(Path::new("/"));
    let lib = root.join(format!("usr/lib/{}-linux-gnu", env::consts::ARCH));
    if staging.is_none() && !lib.join("libxkbcommon-x11.so.0").is_file() {
        eprintln!(
            "System X11 dependencies required. Install libxkbcommon-x11-0 before packaging to include keyboard support."
        );
        return Ok(());
    }
    fs::create_dir_all(dir.join("lib"))?;
    for (package, file) in [
        ("libxkbcommon-x11-0", "libxkbcommon-x11.so.0"),
        ("libxcb-xkb1", "libxcb-xkb.so.1"),
    ] {
        fs::copy(lib.join(file), dir.join("lib").join(file))
            .with_context(|| format!("Copy {file} from {package}"))?;
        let notice = format!("usr/share/doc/{package}/copyright");
        fs::copy(
            root.join(&notice),
            dir.join(format!("{package}-LICENSE.txt")),
        )
        .with_context(|| format!("Copy {notice}"))?;
    }
    Ok(())
}

fn linux(src: &Path, root: &Path, archive: &Path) -> Result<()> {
    ensure!(
        cfg!(target_os = "linux"),
        "Build the Linux package on Linux"
    );
    let dir = root.join(APP);
    resources(&dir)?;
    x11_libraries(&dir)?;
    fs::copy("desktop/justrite.png", dir.join("JustRite.png"))?;
    let bin = dir.join(APP);
    fs::copy(src.join("release/justrite"), &bin)?;
    run(Command::new("chmod").args(["755"]).arg(&bin))?;
    let deps = String::from_utf8(run(Command::new("ldd").arg(&bin))?)?;
    ensure!(
        !deps.contains("not found")
            && !deps.contains("libssl.so")
            && !deps.contains("libcrypto.so"),
        "The Linux executable requires additional libraries: {deps}"
    );
    run(Command::new("tar")
        .args([
            "--owner=0",
            "--group=0",
            "--numeric-owner",
            "--mode=u+rwX,go+rX",
            "-czf",
        ])
        .arg(archive)
        .arg("-C")
        .arg(root)
        .arg(APP))?;
    Ok(())
}

// Exercise the native event loop and the slide canvas after unpacking.
// Local headless builds can skip this by leaving JUSTRITE_TEST_WINDOW unset.
fn test_window(bin: &Path, root: &Path, check: &Path) -> Result<()> {
    use std::{thread, time::Duration};
    let data = check.join("Isolated test library");
    fs::create_dir(&data)?;
    fs::write(data.join("no-startup-check"), "")?;
    let mut child = Command::new(bin)
        .current_dir(check)
        .env("JUSTRITE_DATA", &data)
        .arg(root.join("tests/fixtures/annotation.pptx"))
        .spawn()?;
    let result = (|| -> Result<()> {
        for _ in 0..180 {
            thread::sleep(Duration::from_millis(250));
            ensure!(
                child.try_wait()?.is_none(),
                "The native window exited during startup"
            );
            if super::files(&data)?.iter().any(|dir| {
                dir.join("render-0.png")
                    .metadata()
                    .is_ok_and(|m| m.len() > 1024)
            }) {
                println!("Native window rendered the first PowerPoint slide.");
                return Ok(());
            }
        }
        anyhow::bail!("The native window did not render the presentation in 45 seconds")
    })();
    if child.try_wait()?.is_none() {
        child.kill()?;
    }
    child.wait()?;
    result
}

pub(super) fn package(root: &Path, platform: &str) -> Result<()> {
    let target = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let out = root.join("target/portable");
    fs::create_dir_all(&out)?;
    let tmp = tempfile::tempdir_in(&out)?;
    let filename = match platform {
        "linux" => format!("JustRite-Linux-{}.tar.gz", env::consts::ARCH),
        "macos-universal" => "JustRite-macOS-universal.zip".into(),
        _ => anyhow::bail!("Expected linux, macos-universal or windows"),
    };
    let file = tmp.path().join(&filename);
    let check = tmp.path().join("Extracted package");
    fs::create_dir(&check)?;
    let bin = if platform == "linux" {
        linux(&target, tmp.path(), &file)?;
        run(Command::new("tar")
            .arg("-xzf")
            .arg(&file)
            .arg("-C")
            .arg(&check))?;
        check.join("JustRite/JustRite")
    } else {
        macos(&target, tmp.path(), &file)?;
        run(Command::new("ditto")
            .args(["-x", "-k"])
            .arg(&file)
            .arg(&check))?;
        run(Command::new("codesign")
            .args(["--verify", "--strict", "--deep"])
            .arg(check.join("JustRite.app")))?;
        check.join("JustRite.app/Contents/MacOS/JustRite")
    };
    let report = run(Command::new(&bin)
        .current_dir(&check)
        .env("JUSTRITE_BUILTIN_PDF", "1")
        .arg("--self-test"))
    .context("The extracted app failed the built-in PDF and presentation checks")?;
    println!("{}", String::from_utf8_lossy(&report));
    if env::var_os("JUSTRITE_TEST_WINDOW").is_some() {
        test_window(&bin, root, &check)?;
    }
    let dest = out.join(filename);
    fs::rename(file, &dest)?;
    println!("{}  {}", digest(&dest)?, dest.display());
    Ok(())
}
