use demo::client::Client;

#[test]
fn url_is_versioned() {
    assert_eq!(Client.url(), "v1");
}
