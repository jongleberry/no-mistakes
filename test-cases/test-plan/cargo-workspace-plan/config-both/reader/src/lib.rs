pub fn value() -> &'static str {
    include_str!(concat!("../../fixtures/", "data.txt"))
}
