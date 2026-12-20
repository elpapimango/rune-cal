fn main() {
    // Rune's debug builds need more than Windows' default 1 MiB main-thread stack.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
    }
}
