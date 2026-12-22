macro_rules! check { ($n:ident, $e:expr) => { #[test] fn $n() { assert_eq!($e, 1); } } }
check!(total_is_one, core_lib::price::total());
