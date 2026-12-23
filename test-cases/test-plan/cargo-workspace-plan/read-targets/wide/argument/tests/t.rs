#[test]
fn guard() {
    outside::check!(std::fs::read_to_string("data.txt"));
}
