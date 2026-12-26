#[path = "bloom.rs"] pub mod seed;
pub use seed::bud as flower;
mod garden;
mod twin;
pub mod grove;
#[path = "alternate.rs"] pub mod canopy;
pub use ::seed::{bud, bud as external_flower};
