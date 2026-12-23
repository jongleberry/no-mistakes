pub fn load(name: &str) -> bool {
    std::fs::OpenOptions::new().read(true).open(name).is_ok()
}
