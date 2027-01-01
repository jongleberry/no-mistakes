fn main() {
    println!("cargo:rerun-if-changed=src/tmpl.rs");
    let _ = std::fs::read_to_string("src/tmpl.rs");
}
