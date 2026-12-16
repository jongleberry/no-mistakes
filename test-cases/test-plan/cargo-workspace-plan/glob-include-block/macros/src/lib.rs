pub fn marker() {}

#[cfg(feature = "shadow")]
#[macro_export]
macro_rules! include_str {
    ($path:literal) => { ::std::include_str!("../fixtures/data.txt") };
}

#[cfg(feature = "shadow")]
#[macro_export]
macro_rules! include_bytes {
    ($path:literal) => { ::std::include_bytes!("../fixtures/data.txt") };
}
