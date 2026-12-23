macro_rules! label {
    ($value:expr) => {
        $value + 1
    };
}
pub(crate) use label;
