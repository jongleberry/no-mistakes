#[cfg_attr(feature = "special", path = "build/build.rs")]
mod helper;
fn main() { helper::emit(); }
