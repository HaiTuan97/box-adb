use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BOX_ADB_AGENT_DIR");
    println!("cargo:rustc-check-cfg=cfg(box_embedded_agent)");
    let Some(input) = env::var_os("BOX_ADB_AGENT_DIR").map(PathBuf::from) else {
        return;
    };
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    for name in ["classes.dex", "libbox_agent.so", "agent-id"] {
        let source = input.join(name);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(&source, output.join(name))
            .unwrap_or_else(|error| panic!("copy {}: {error}", source.display()));
    }
    let id = fs::read_to_string(output.join("agent-id")).expect("read agent-id");
    let id = id.trim();
    assert!(
        id.len() == 24
            && id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "agent-id must contain 24 lowercase hexadecimal digits"
    );
    println!("cargo:rustc-env=BOX_ADB_EMBEDDED_ID={id}");
    println!("cargo:rustc-cfg=box_embedded_agent");
}
