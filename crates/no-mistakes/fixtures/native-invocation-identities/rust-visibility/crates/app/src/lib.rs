pub mod brush;
pub mod convert;
pub mod left;
pub mod models;
pub mod paint;
pub mod palette;
pub mod prelude;
pub mod right;
pub mod scoped;
mod shared;
pub mod shadows;
pub mod workspace_import;

include!("included.rs");

pub use palette::Color;

pub fn uses_shared() -> u8 {
    shared::open()
}
