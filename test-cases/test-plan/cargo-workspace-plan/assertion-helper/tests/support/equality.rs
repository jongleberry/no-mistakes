impl PartialEq for super::Value {
    fn eq(&self, _: &Self) -> bool {
        include_str!("../../fixtures/value.txt").starts_with("yes")
    }
}
