mod build;
include!("emit.rs");
fn main() { build::prepare(); emit(); }
