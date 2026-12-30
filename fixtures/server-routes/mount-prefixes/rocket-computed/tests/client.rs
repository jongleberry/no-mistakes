#[test]
fn bins_client() {
    let _ = reqwest::get("http://localhost/v1/bins");
}
