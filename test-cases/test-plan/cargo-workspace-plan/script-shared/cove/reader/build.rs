#[path = "../shared.rs"]
mod shared;
fn main() {
    shared::read();
    let _ = std::fs::read_to_string("../fixtures/build.rs");
    for file in include!("inputs.rs") {
        println!("cargo:rerun-if-changed={file}");
    }
}
