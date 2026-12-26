#[path = "../kite/src/x.rs"]
mod x;
#[path = "src/own.rs"]
mod own;
include!("../kite/src/y.rs");
fn main() {
    let _ = (x::value(), own::tag(), included_value());
}
