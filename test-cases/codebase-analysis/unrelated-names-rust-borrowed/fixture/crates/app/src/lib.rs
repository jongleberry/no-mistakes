pub mod widget;

include!("../../kit/src/part.rs");

#[cfg_attr(unix, path = "../../kit/src/cond.rs")]
mod cond;
