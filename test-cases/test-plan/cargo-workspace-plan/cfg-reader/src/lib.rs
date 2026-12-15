#[cfg(test)]
cfg_if::cfg_if! {
    if #[cfg(debug_assertions)] {
        #[test]
        fn hidden_reader() {
            assert!(!include_str!("../fixtures/data.txt").is_empty());
        }
    }
}
