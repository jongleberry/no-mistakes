fn main() {
    println!("cargo:rerun-if-changed=src/tmpl.rs");
    let _ = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tmpl.rs"),
    );
}
