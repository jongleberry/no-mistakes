#[test]
fn bins_client() {
    let _ = reqwest::blocking::get("http://example.test/v1/bins");
}
