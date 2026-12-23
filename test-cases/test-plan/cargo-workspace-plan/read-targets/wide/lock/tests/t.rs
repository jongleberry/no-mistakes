#[test]
fn guard() {
    let lock = std::sync::RwLock::new(1);
    println!("{}", lock.read().unwrap());
}
