#[path = "src/build.rs"]
mod build;
fn main() {
    let _ = include!("rows.rs");
    let _ = include_str!("../kite/fixtures/seed.rs");
    let _ = std::fs::read_to_string("fixtures/build.rs");
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
    #[path = "local/build.rs"]
    mod local;
    local::emit();
    build::emit();
}
#[cfg_attr(feature = "special", path = "hidden")]
mod helper {
    pub mod build;
}
