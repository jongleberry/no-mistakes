pub fn read() {
    let path = std::env::var("P").unwrap();
    let _ = std::fs::read_to_string(path);
}
