pub mod sub;
pub mod consumer;

#[path = "custom_mod.rs"]
pub mod custom;

pub use crate::sub::RenamedExport as AliasedExport;
pub use crate::sub::*;

#[unsafe(no_mangle)]
pub extern "C" fn unsafe_abi() -> i32 {
    1
}
