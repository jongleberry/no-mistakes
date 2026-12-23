pub fn load(name: &str) -> String {
    std::fs::read_to_string(name).unwrap()
}
