fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // MuPDF's bundled harfbuzz is C++, and the NDK has no libstdc++: link LLVM's libc++ (shipped in the APK).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-lc++_shared");
    }
}
