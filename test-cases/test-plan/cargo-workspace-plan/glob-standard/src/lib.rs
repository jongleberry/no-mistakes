pub mod hidden;
#[macro_export]
macro_rules! assert {
    () => { std::assert!($crate::hidden::value()) };
}
