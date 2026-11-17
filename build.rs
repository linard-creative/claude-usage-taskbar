fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("compile ui/app.slint");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_icon();
    }
}

// The exe's icon in Explorer, Start and Task Manager. Regenerate the .ico from
// assets/claude-usage-icon.png with scripts/make-ico.ps1 if the artwork changes.
#[cfg(windows)]
fn embed_icon() {
    println!("cargo:rerun-if-changed=assets/claude-usage-icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/claude-usage-icon.ico")
        .compile()
        .expect("embed app icon");
}

#[cfg(not(windows))]
fn embed_icon() {}
