use super::{extract_elixir, extract_ruby, normalize_route_pattern};

fn extract_dotnet(source: &str) -> Vec<String> {
    super::super::http_evidence::call_paths_from_facts(&super::extract_dotnet_facts(source))
}

fn extract_go(source: &str) -> Vec<String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .expect("compatible Go grammar");
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let facts = if tree.root_node().has_error()
        && !source
            .lines()
            .any(|line| line.trim_start().starts_with("package "))
    {
        let wrapped = format!("package _\nfunc _() {{\n{source}\n}}");
        parser
            .parse(&wrapped, None)
            .map(|t| super::extract_go_facts_from_tree(&t, &wrapped))
            .unwrap_or_default()
    } else {
        super::extract_go_facts_from_tree(&tree, source)
    };
    super::super::http_evidence::call_paths_from_facts(&facts)
}

fn extract_rust(source: &str) -> Vec<String> {
    let parsed =
        syn::parse_file(source).or_else(|_| syn::parse_file(&format!("fn f() {{\n{source};\n}}")));
    let Ok(file) = parsed else {
        return Vec::new();
    };
    super::super::http_evidence::call_paths_from_facts(&super::extract_rust_facts_from_file(&file))
}

fn python_paths(source: &str) -> Vec<String> {
    super::extract_python(source, &super::super::strip::mask_strings(source))
}

#[test]
fn static_literals_keep_a_path_and_computed_urls_do_not() {
    assert_eq!(python_paths(r#"requests.get("/users")"#), vec!["/users"]);
    assert!(python_paths(r#"requests.get("https://api.example.invalid/users?x=1")"#).is_empty());
    assert!(python_paths(r#"requests.get("//api.example.invalid/users")"#).is_empty());
    assert_eq!(
        python_paths(r#"requests.get("/users?next=https://api.example.invalid")"#),
        vec!["/users"]
    );
    assert!(python_paths(r#"requests.get(f"/users/{user_id}")"#).is_empty());
    assert!(python_paths(r#"requests.get(url)"#).is_empty());
    assert_eq!(extract_go(r#"http.Get("/users")"#), vec!["/users"]);
    assert_eq!(extract_go("`unused`\nhttp.Get(`/health`)"), vec!["/health"]);
    assert!(extract_go(r#"http.Get(fmt.Sprintf("/users/%s", id))"#).is_empty());
    assert_eq!(extract_rust(r#"reqwest::get("/users")"#), vec!["/users"]);
    assert!(extract_rust(r#"reqwest::get(format!("/users/{}", id))"#).is_empty());
    assert_eq!(extract_ruby(r#"Faraday.get("/users")"#), vec!["/users"]);
    assert!(extract_ruby(r#"Faraday.get(path)"#).is_empty());
    assert_eq!(extract_php(r#"Http::get('/users')"#), vec!["/users"]);
    assert!(extract_php(r#"Http::get($url)"#).is_empty());
    assert_eq!(
        extract_jvm(r#"rest.getForObject("/api/users", String.class)"#),
        vec!["/api/users"]
    );
    assert!(extract_jvm(r#"rest.getForObject(url, String.class)"#).is_empty());
    assert!(extract_jvm(r#"map.put("/users", 1)"#).is_empty());
    assert_eq!(extract_elixir(r#"Req.get("/users")"#), vec!["/users"]);
    assert!(extract_elixir(r#"Req.get("/users/" <> id)"#).is_empty());
    assert_eq!(
        extract_dotnet(r#"client.GetAsync("/users")"#),
        vec!["/users"]
    );
    assert!(extract_dotnet(r#"client.GetAsync($"/users/{id}")"#).is_empty());
}

#[test]
fn loopback_clients_match_without_treating_other_hosts_as_local() {
    assert_eq!(
        python_paths(r#"requests.get("http://localhost:8080/users?x=1")"#),
        vec!["/users"]
    );
    assert_eq!(
        extract_go(r#"http.Get("http://127.0.0.1/users")"#),
        vec!["/users"]
    );
    assert_eq!(
        extract_rust(r#"reqwest::get("https://[::1]/users")"#),
        vec!["/users"]
    );
    assert!(python_paths(r#"requests.get("http://localhost.example.invalid/users")"#).is_empty());
    assert!(extract_go(r#"http.Get("http://192.0.2.1/users")"#).is_empty());
    assert!(extract_go(r#"http.Get("ftp://localhost/users")"#).is_empty());
}

#[test]
fn python_lint_ignores_strings_and_retains_encoded_literals() {
    let code = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/python/computed.py"
    ));
    assert!(python_paths(code).is_empty());
    let code = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/python/client.py"
    ));
    assert!(python_paths(code).contains(&"/customers/jane%20doe".to_string()));
    assert!(python_paths(r#"requests.get("/users/%s")"#).is_empty());
}

#[test]
fn jvm_uri_creation_requires_a_supported_client_call() {
    assert!(extract_jvm(r#"URI.create("/api/users")"#).is_empty());
    assert_eq!(
        extract_jvm(r#"rest.getForObject(URI.create("/api/users"), String.class)"#),
        vec!["/api/users"]
    );
}

#[test]
fn client_paths_match_normalized_route_patterns() {
    assert_eq!(normalize_route_pattern("users/"), "/users");
    assert_eq!(normalize_route_pattern("/api/users?query=1"), "/api/users");
    assert_eq!(normalize_route_pattern(""), "/");
    assert_eq!(normalize_route_pattern("/users/{id:int}"), "/users/:id");
    assert_eq!(normalize_route_pattern("/items/<id>"), "/items/:id");
    assert_eq!(normalize_route_pattern("/files/<path..>"), "/files/**");
}

#[test]
fn client_argument_boundaries_preserve_static_literals() {
    let go = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/go/client.go"
    ));
    assert_eq!(
        extract_go(go),
        ["/nested-context", "/plain-context", "/users"]
    );

    let rust = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/rust/src/client.rs"
    ));
    assert_eq!(extract_rust(rust), ["/chained", "/users"]);

    let ruby = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/rails/client.rb"
    ));
    let computed_ruby = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/http-clients/rails/computed.rb"
    ));
    assert_eq!(extract_ruby(ruby), ["/bare", "/users", "/wrapped"]);
    assert!(extract_ruby(computed_ruby).is_empty());
}

#[test]
fn go_client_calls_in_raw_string_examples_are_not_edges() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/client.go"
    ));
    assert_eq!(extract_go(source), ["/exports", "/reports"]);
}

#[path = "http_client_recovery_tests.rs"]
mod recovery;

#[test]
fn opposite_quotes_do_not_end_static_url_literals() {
    let python = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/client.py"
    ));
    let ruby = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/client.rb"
    ));
    let php = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/client.php"
    ));
    assert_eq!(
        python_paths(python),
        ["/escaped-python", "/teams", "/users"]
    );
    assert_eq!(
        extract_ruby(ruby),
        [
            "/escaped-bare",
            "/escaped-net",
            "/escaped-ruby",
            "/exports",
            "/teams",
            "/users"
        ]
    );
    assert_eq!(
        extract_php(php),
        ["/escaped-php", "/escaped-request", "/teams", "/users"]
    );
}

#[test]
fn go_post_form_records_the_target() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/native-http-evidence/go-service/client.go"
    ));
    assert!(extract_go(source).contains(&"/wrapped".to_owned()));
}

fn extract_php(source: &str) -> Vec<String> {
    super::super::http_evidence::call_paths_from_facts(&super::extract_php(source))
}
fn extract_jvm(source: &str) -> Vec<String> {
    super::super::http_evidence::call_paths_from_facts(&super::extract_jvm(source))
}
