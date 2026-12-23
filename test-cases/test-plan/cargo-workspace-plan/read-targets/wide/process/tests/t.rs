#[test]
fn guard() {
    println!("run");
    std::process::Command::new("cat").status().ok();
}
