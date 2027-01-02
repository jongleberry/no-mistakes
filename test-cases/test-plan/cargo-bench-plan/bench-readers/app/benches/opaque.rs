fn main() {
    let _ = std::fs::read(std::env::var("SOURCE").unwrap());
}
