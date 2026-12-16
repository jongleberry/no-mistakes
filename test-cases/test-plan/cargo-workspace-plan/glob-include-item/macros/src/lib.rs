#[macro_export]
macro_rules! include {
    ($path:literal) => {
        #[test]
        fn generated() {
            let _ = ::std::include_str!("../fixtures/data.txt");
        }
    };
}
