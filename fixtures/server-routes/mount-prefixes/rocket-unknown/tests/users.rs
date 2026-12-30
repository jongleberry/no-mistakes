#[test]
fn users() {
    let _ = reqwest::get("http://localhost/api/users");
}
