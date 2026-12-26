impl crate::types::Writer {
    pub fn write_fmt(&mut self, _: std::fmt::Arguments<'_>) -> std::fmt::Result {
        std::fs::read_to_string("fixtures/data.txt").unwrap();
        Ok(())
    }
}
