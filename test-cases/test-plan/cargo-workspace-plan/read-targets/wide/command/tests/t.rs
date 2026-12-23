use std::process::Command as Shell;

#[test]
fn guard() {
    println!("read");
    Shell::new("cat").arg("price.rs").status().ok();
}
