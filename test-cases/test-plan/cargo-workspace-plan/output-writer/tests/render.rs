#[test]
fn rendered() {
    std::write!(&mut subject::types::Writer, "data").unwrap();
}
