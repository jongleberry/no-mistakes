impl std::ops::Deref for super::Value {
    type Target = str;
    fn deref(&self) -> &str {
        include_str!("../../fixtures/value.txt")
    }
}
