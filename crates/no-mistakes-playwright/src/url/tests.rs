use super::absolute_url_path;

#[test]
fn absolute_urls_give_their_path_and_other_text_gives_none() {
    for (url, path) in [
        ("http://localhost:3000/cart?step=2", Some("/cart?step=2")),
        ("https://shop.example", Some("/")),
        ("https://shop.example?ref=mail/cart", Some("/")),
        ("https://shop.example#/cart", Some("/")),
        ("/cart", None),
        ("${origin}/cart", None),
    ] {
        assert_eq!(absolute_url_path(url), path, "{url}");
    }
}
