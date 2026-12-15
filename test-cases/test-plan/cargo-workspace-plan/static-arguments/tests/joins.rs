fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

#[test]
fn ordinary_joins() {
    let parts = ["a", "b"];
    let _ = parts.join("/");
    let _ = words("a b").join(", ");
    let _ = (parts.iter().copied()).collect::<Vec<_>>().join("-");
    std::thread::spawn(|| ()).join().unwrap();
}
