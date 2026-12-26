#[path = "src/build.rs"]
mod build;
fn main() {
    #[path = "local/build.rs"]
    mod local;
    local::emit();
    build::emit();
}
