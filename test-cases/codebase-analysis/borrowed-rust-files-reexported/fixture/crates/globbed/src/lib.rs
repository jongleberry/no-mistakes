pub mod helper;
pub use helper::*;

include!(concat!("../../kit/src/globbed/", "joined.rs"));

#[cfg_attr(unix, path = "../../kit/src/globbed/cond.rs")]
mod cond;

#[cfg_attr(unix, path = "unix/stand_in.rs")]
mod stand_in;

macro_rules! expanded {
    () => {
        include!("../../kit/src/globbed/expanded.rs");
    };
}
expanded!();

pub fn rooted() {}

pub fn in_function() {
    #[path = "../../kit/src/globbed/in_function.rs"]
    mod inner;
}

pub mod deeper {
    pub struct Beside;

    macro_rules! nested {
        () => {
            mod below {
                include!("../../kit/src/globbed/nested.rs");
            }
        };
    }
    nested!();
}
