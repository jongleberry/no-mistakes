#[test]
fn guard() {
    println!("open");
    for name in ["price.rs"] {
        std::fs::OpenOptions::new().read(true).open(name).ok();
    }
}
