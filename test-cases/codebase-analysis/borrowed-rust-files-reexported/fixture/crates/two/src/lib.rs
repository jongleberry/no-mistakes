pub mod helper;

macro_rules! shared {
    () => {
        include!("../../kit/src/for_two.rs");
    };
}
shared!();

#[cfg_attr(unix, macro_export)]
macro_rules! offered {
    () => {
        include!("../../kit/src/offered_by_two.rs");
    };
}
offered!();
