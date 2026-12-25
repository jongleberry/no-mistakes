pub mod helper;

macro_rules! munch {
    () => {};
    ($head:ident $($tail:ident)*) => {
        include!(concat!("../../kit/src/", stringify!($head), "/munched.rs"));
        munch!($($tail)*);
    };
}
munch!(first second);
