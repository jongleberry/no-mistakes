mod broken;
fn main() {}
include!("missing.rs");
include!(env!("GENERATED_SOURCE"));
