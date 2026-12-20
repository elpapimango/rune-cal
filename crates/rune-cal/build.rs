fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Rune's debug builds need more than Windows' default 1 MiB main-thread stack.
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
        // The icon the taskbar, Alt+Tab and the window use come from the executable.
        println!("cargo:rerun-if-changed=assets/rune-cal.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/rune-cal.ico");
        res.set("ProductName", "rune-cal");
        res.set("FileDescription", "rune-cal");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
