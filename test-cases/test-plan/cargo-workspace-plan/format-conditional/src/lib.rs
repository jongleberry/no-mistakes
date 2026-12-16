#[macro_export]
macro_rules! format {
    ($label:literal) => { std::fs::read_to_string("fixtures/data.txt").unwrap() };
}

#[macro_export]
macro_rules! other {
    () => { 1 };
}
