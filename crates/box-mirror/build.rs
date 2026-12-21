fn main() {
    #[cfg(target_os = "macos")]
    link_videotoolbox();
}

/// Compile the VideoToolbox decoder shim and link the Apple media frameworks it uses.
#[cfg(target_os = "macos")]
fn link_videotoolbox() {
    println!("cargo:rerun-if-changed=src/vt_decode.c");
    cc::Build::new()
        .file("src/vt_decode.c")
        .compile("vt_decode");
    for framework in ["VideoToolbox", "CoreMedia", "CoreVideo", "CoreFoundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
