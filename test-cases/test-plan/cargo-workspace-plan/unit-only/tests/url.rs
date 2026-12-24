use demo::client::Client;

#[test]
fn url_is_first() {
    assert_eq!(Client.url(), 1);
}
