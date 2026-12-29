//! Assemble a relocatable Linux folder or a Universal 2 macOS application.
use super::{Command, Context, File, Path, PathBuf, Result, Write, digest, ensure, env, fs, run};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const APP: &str = "JustRite";

fn resources(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    for name in [
        "desktop/fonts/Inter-LICENSE.txt",
        "desktop/fonts/Caveat-LICENSE.txt",
        "docs/dependencies.md",
        "docs/portable.md",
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

fn linux(src: &Path, root: &Path, archive: &Path) -> Result<()> {
    ensure!(
        cfg!(target_os = "linux"),
        "Build the Linux package on Linux"
    );
    let dir = root.join(APP);
    resources(&dir)?;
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
    let report = run(Command::new(&bin).current_dir(&check).arg("--self-test"))
        .context("The extracted app failed its document checks")?;
    println!("{}", String::from_utf8_lossy(&report));
    let dest = out.join(filename);
    fs::rename(file, &dest)?;
    println!("{}  {}", digest(&dest)?, dest.display());
    Ok(())
}
