#[test]
fn rendered() {
    let _ = format!("result: {}", subject::render("size", 3));
}
