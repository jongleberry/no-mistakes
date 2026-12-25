pub mod helper;

macro_rules! shared {
    () => {
        include!("../../kit/src/for_one.rs");
    };
}
shared!();

#[macro_export]
macro_rules! offered {
    () => {
        include!("../../kit/src/offered_by_one.rs");
    };
}

macro_rules! make {
    () => {
        macro_rules! made {
            () => {
                include!("../../kit/src/made.rs");
            };
        }
    };
}
make!();
made!();

macro_rules! called_elsewhere {
    () => {
        include!("deep.rs");
    };
}
#[path = "../../kit/src/calls.rs"]
mod calls;
