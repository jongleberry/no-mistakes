use super::{comparable_origin, is_local_origin, split_origin};
use crate::playwright_config::UnreadableBrowserSetting;

#[test]
fn relative_gotos_resolve_against_each_known_project_directory() {
    let bases = [
        "https://shop.example/photo/".to_owned(),
        "https://shop.example/cart".to_owned(),
    ];
    assert_eq!(super::navigation_paths("42", &bases), ["/42", "/photo/42"]);
    assert_eq!(super::navigation_paths("../cart", &bases), ["/cart"]);
    assert_eq!(
        super::navigation_paths("https://shop.example/photo/42", &bases),
        ["/photo/42"]
    );
    for raw in [
        "//external.org/42",
        "https://shop.example.evil/photo/42",
        "data:text/plain,42",
    ] {
        assert!(super::navigation_paths(raw, &bases).is_empty());
    }
    assert!(super::navigation_paths("42", &[]).is_empty());
    assert!(!super::relative_goto("**/42"));
    assert!(!super::relative_goto("${id}"));
    assert_eq!(
        super::navigation_paths("42", &["http://localhost:${port}/photo/".into()]),
        ["/photo/42"]
    );
    assert_eq!(
        super::navigation_paths(
            "http://localhost:${port}/photo/${id}",
            &["http://localhost:${port}/photo/".into()]
        ),
        ["/photo/${id}"]
    );
}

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
fn origins_compare_without_case_user_name_and_default_port() {
    for (origin, comparable) in [
        ("https://Shop.Example.com", "https://shop.example.com"),
        ("https://shop.example.com:443", "https://shop.example.com"),
        ("http://user:secret@web:80", "http://web"),
        ("http://[::1]:80", "http://[::1]"),
        ("http://shop.example.com:443", "http://shop.example.com:443"),
        ("http://localhost:${port}", "http://localhost:${port}"),
        ("shop", "shop"),
    ] {
        assert_eq!(comparable_origin(origin), comparable, "{origin}");
    }
}

#[test]
fn an_unread_base_url_answers_its_written_origin_in_any_spelling() {
    let unread = UnreadableBrowserSetting {
        key: "baseURL",
        file: "playwright.config.ts".into(),
        line: 1,
        written_urls: vec!["https://shop.example.com/photo/".into()],
    };
    for (url, path) in [
        ("https://shop.example.com/login", Some("/login")),
        ("https://shop.example.com/photo/42", Some("/photo/42")),
        ("https://shop.example.com:443/login", Some("/login")),
        ("https://Shop.example.com/login", Some("/login")),
        ("http://localhost:${port}/login", Some("/login")),
        ("https://shop.example.com:8443/login", None),
        ("https://docs.example.com/login", None),
    ] {
        assert_eq!(unread.app_path(url).as_deref(), path, "{url}");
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
