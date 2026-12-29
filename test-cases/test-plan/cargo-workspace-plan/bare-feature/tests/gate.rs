#[test]
fn gate() {
    if !cfg!(feature = "png") {
        assert!(!subject::enabled());
    } else {
        assert!(!include_str!("../data").is_empty());
    }
}
