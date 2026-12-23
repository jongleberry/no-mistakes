#[test]
fn guard() {
    println!("probe");
    for name in ["price.rs"] {
        std::env::current_dir().unwrap().join(name).exists();
    }
}
