fn label(path: &std::path::Path) -> String {
    format!("{}", path.display())
}

#[test]
fn guard() {
    println!("named");
    let _ = label;
}
