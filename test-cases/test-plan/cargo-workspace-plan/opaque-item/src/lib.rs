#[cfg(test)]
macro_rules! custom_test_macro {
    () => {
        #[test]
        fn generated() { assert_eq!(super::macro_val(), 2); }
    };
}

pub mod macro_host;
