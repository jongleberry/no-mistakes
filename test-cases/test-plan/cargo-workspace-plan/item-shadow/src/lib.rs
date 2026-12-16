#[macro_export]
macro_rules! include {
    ($path:literal) => {
        fn value() -> String {
            std::fs::read_to_string("fixtures/data.txt").unwrap()
        }
    };
}
