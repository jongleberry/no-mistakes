pub mod smtp;
pub mod store;
pub mod widget;
mod wedge;

// Compiled into this crate too, although `codegen` is no dependency of it.
#[path = "../../codegen/src/shim.rs"]
mod shim;
