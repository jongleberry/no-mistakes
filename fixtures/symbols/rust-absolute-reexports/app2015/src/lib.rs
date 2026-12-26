extern crate seed as dep_seed;
mod seed;
pub use ::seed::bud as legacy_local_bud;
pub use ::dep_seed::petal as legacy_dep_petal;
mod consumer;
