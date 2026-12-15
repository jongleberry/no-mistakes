fn read(root: &std::path::Path, name: &str) -> Vec<u8> {
    std::fs::read(root.join(name)).unwrap()
}

#[test]
fn opaque() {
    let root = std::env::current_dir().unwrap();
    let name = String::from("fix") + "tures/" + "data.txt";
    assert!(!read(&root, &name).is_empty());
}
