pub mod badge;
pub mod codec;
pub mod consumer;
pub mod faults;
pub mod joiner;
pub mod nested_macro_caller;
pub mod nested_shadowed_caller;
pub mod other_badge;
pub mod qualified_internal_caller;
pub mod shadowed_macro_caller;
pub mod split_impl;
pub mod std_fmt_caller;

pub use crate::badge::Badge;
pub use crate::codec::encode;
pub use crate::faults::Error;
