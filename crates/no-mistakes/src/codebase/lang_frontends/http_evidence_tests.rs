use super::*;

#[test]
fn joins_and_matches_http_evidence() {
    assert_eq!(join_route_prefix("/api/", "/users"), "/api/users");
    assert_eq!(join_route_prefix("", "health"), "/health");
    assert_eq!(join_route_prefix("/api", ""), "/api");
    assert_eq!(join_route_prefix("", ""), "/");
    assert!(methods_compatible("GET", "get", false));
    assert!(methods_compatible("*", "POST", false));
    assert!(methods_compatible("POST", "*", false));
    assert!(methods_compatible("DELETE", "ALL", false));
    assert!(!methods_compatible("GET", "POST", false));
    assert!(methods_compatible("HEAD", "GET", true));
    assert!(!methods_compatible("HEAD", "GET", false));
    assert!(!methods_compatible("GET", "HEAD", true));
    assert!(!methods_compatible("HEAD", "POST", true));
    assert_eq!(
        static_client_path("https://localhost:3000/api/users?a=1", false).as_deref(),
        Some("/api/users")
    );
    assert_eq!(
        static_client_path("https://127.0.0.1:8080/api/orders", false).as_deref(),
        Some("/api/orders")
    );
    assert_eq!(
        static_client_path("https://external.example.com/api/orders", false),
        None
    );
    assert_eq!(static_client_path("/api/{id}", false), None);
    assert_eq!(static_client_path("/api/$id", false), None);
    assert_eq!(
        static_client_path("https://external.example.com/api/orders", true).as_deref(),
        Some("/api/orders")
    );
    assert_eq!(static_client_path("ftp://localhost/api", false), None);
    for (raw, expected) in [
        ("get", "GET"),
        ("post", "POST"),
        ("put", "PUT"),
        ("patch", "PATCH"),
        ("delete", "DELETE"),
        ("head", "HEAD"),
        ("options", "OPTIONS"),
        ("trace", "TRACE"),
        ("connect", "CONNECT"),
        ("any", "*"),
        ("all", "*"),
        ("custom", "*"),
    ] {
        assert_eq!(normalize_http_method(raw), expected);
    }
    assert_eq!(unquote_any_string(r#"r"/a""#), Some("/a"));
    assert_eq!(unquote_any_string("r'/b'"), Some("/b"));
    assert_eq!(unquote_any_string(r#"@"/c""#), Some("/c"));
    assert_eq!(unquote_any_string("`/d`"), Some("/d"));
    assert_eq!(unquote_any_string("'/e'"), Some("/e"));
}
