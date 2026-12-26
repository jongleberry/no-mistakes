#[path = "../bin_helper.rs"]
pub mod helper;
pub use crate::helper::spark as bin_spark;
pub use petals::canopy::shaded::rain as lib_rain;
#[path = "../bin_caller.rs"]
mod bin_caller;
fn main() {
    bin_caller::run();
}
