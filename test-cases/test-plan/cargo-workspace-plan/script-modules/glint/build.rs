#[path = "src/build.rs"]
mod build;
fn main() {
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
    #[path = "local/build.rs"]
    mod local;
    local::emit();
    build::emit();
}
