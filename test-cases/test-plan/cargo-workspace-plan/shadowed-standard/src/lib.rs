pub mod hidden;
#[macro_export]
macro_rules! check {
    () => { std::assert!($crate::hidden::value()) };
}
