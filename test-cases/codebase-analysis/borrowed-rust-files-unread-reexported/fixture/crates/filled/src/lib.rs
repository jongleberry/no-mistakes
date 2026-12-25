pub mod helper;
pub use helper::*;

macro_rules! filled {
    ($name:literal) => {
        include!(concat!(env!("PARTS"), "/", $name, "/chosen.rs"));
    };
}
filled!("named");
