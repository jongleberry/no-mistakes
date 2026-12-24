use super::{is_local_origin, split_origin};

#[test]
fn absolute_urls_split_into_origin_and_path() {
    for (url, path) in [
        (
            "http://localhost:3000/cart?step=2",
            Some(("http://localhost:3000", "/cart?step=2")),
        ),
        ("https://shop.example", Some(("https://shop.example", "/"))),
        (
            "https://shop.example?ref=mail/cart",
            Some(("https://shop.example", "/")),
        ),
        (
            "https://shop.example#/cart",
            Some(("https://shop.example", "/")),
        ),
        ("/cart", None),
        ("${origin}/cart", None),
    ] {
        assert_eq!(split_origin(url), path, "{url}");
    }
}

#[test]
fn only_hosts_that_no_public_site_can_have_are_local() {
    for origin in [
        "http://localhost:3000",
        "http://user:secret@localhost",
        "http://shop.localhost:3000",
        "https://shop.test",
        "http://web:3000",
        "http://127.0.0.1:3000",
        "http://192.168.1.20",
        "http://0.0.0.0:3000",
        "http://[::1]:3000",
        "http://[::]:3000",
        "http://[fd12:3456::1]",
        "http://[fe80::1]:3000",
    ] {
        assert!(is_local_origin(origin), "{origin}");
    }
    for origin in [
        "https://docs.example.com",
        "https://localhost.example.com",
        "http://8.8.8.8",
        "http://[2606:4700::1111]:3000",
        "http://[${host}]:3000",
        "https://${host}",
    ] {
        assert!(!is_local_origin(origin), "{origin}");
    }
}
