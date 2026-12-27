pub mod alpha;
pub mod beta;
pub mod calls_dual;
pub mod calls_dual_fmt;
pub mod calls_fmt;
pub mod calls_mixed;
pub mod calls_trait;
pub mod downstream;
pub mod dual_alias;
pub mod dual_fmt_alias;
pub mod fmt_reexport;
pub mod mixed;
pub mod other_record;
pub mod qualified_impl;
pub mod record;
pub mod trait_reexport;
pub mod traits;
pub mod use_alpha;
pub mod use_gleam;
pub mod use_other_record;
pub mod use_record;

pub use crate::alpha::spark;
pub use crate::alpha::spark as gleam;
pub use crate::beta::glow;
pub use crate::record::Record;
pub mod limits;
pub mod patterns;
pub mod uses_pattern;
pub mod nested;
pub mod uses_nested;
pub mod receiver;

pub fn identity(spark: u32) -> u32 {
    spark
}
