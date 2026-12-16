#[macro_export]
macro_rules! include_str {
    ($path:literal) => { ::std::include_str!("../fixtures/data.txt") };
}
