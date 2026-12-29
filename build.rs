fn main() {
    // MinGW resolves BCryptGenRandom for vendored OpenSSL after the static archive.
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu") {
        println!("cargo:rustc-link-arg=-lbcrypt");
    }
    #[cfg(feature = "desktop")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=desktop/windows.rc");
        println!("cargo:rerun-if-changed=desktop/justrite.ico");
        embed_resource::compile("desktop/windows.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Compile JustRite Windows resources");
    }
}
