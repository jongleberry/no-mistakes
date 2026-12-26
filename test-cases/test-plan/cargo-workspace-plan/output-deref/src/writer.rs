impl std::ops::Deref for crate::types::Writer {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}

impl std::ops::DerefMut for crate::types::Writer {
    fn deref_mut(&mut self) -> &mut String {
        std::fs::read_to_string("fixtures/data.txt").unwrap();
        &mut self.0
    }
}
