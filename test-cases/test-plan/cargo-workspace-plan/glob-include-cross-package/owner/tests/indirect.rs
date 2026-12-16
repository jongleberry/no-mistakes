#[test]
fn indirect() {
    let directory = "fixtures";
    let name = "data.txt";
    let path = directory.to_owned() + "/" + name;
    let load = std::fs::read::<String>;
    assert!(!load(path).unwrap().is_empty());
}
