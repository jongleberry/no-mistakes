pub mod helper;
pub use helper::{CondItem, ExpandedItem, JoinedItem};

pub mod joined {
    include!(concat!("../../kit/src/named/", "joined.rs"));
}

#[cfg_attr(unix, path = "../../kit/src/named/cond.rs")]
mod cond;

macro_rules! expanded {
    () => {
        #[path = "../../kit/src/named/expanded.rs"]
        mod expanded;
    };
}
expanded!();
