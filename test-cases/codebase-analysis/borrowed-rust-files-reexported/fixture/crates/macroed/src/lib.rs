pub mod helper;

macro_rules! exports {
    () => {
        pub use helper::*;
    };
}
exports!();

#[cfg_attr(unix, path = "../../kit/src/by_macroed.rs")]
mod by_macroed;
