macro_rules! println {
    ($file:literal) => { std::fs::read_to_string("fixtures/data.txt").unwrap() };
}
