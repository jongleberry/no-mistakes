fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let Some(tree) = super::parse_go(source) else {
        return Vec::new();
    };
    crate::codebase::lang_frontends::route_pairs_from_facts(
        &super::extract_with_summary(&tree, source).0,
    )
}

#[test]
fn chi_inline_middleware_keeps_the_route_prefix() {
    let routes = extract_http_routes(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/server-routes/chi-with/routes.go"
    )));
    assert_eq!(
        routes,
        [
            ("/cart/lines", "List"),
            ("/service/ping", "List"),
            ("/shop/all", "http.HandlerFunc(List)"),
            ("/shop/assigned", "List"),
            ("/shop/chain", "List"),
            ("/shop/detail", "List"),
            ("/shop/items", "List"),
            ("/shop/nested/status", "List"),
            ("/shop/wrapped", "List"),
        ]
        .map(|(path, handler)| (path.to_owned(), handler.to_owned()))
    );
}

#[test]
fn router_fields_use_declarations_instead_of_field_spelling() {
    let routes = extract_http_routes(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/go-router-fields.go.txt"
    )));
    for path in ["/field", "/typed", "/external"] {
        assert!(routes.contains(&(path.into(), "List".into())), "{routes:?}");
    }
    assert!(!routes.iter().any(|(path, _)| path == "/fake"));
}

#[test]
fn literal_net_http_and_mux_registrations_extract_handlers() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/go-route-quote-forms.go.txt"
    ));
    let routes = extract_http_routes(source);
    assert!(routes.contains(&("/health".into(), "Health".into())));
    assert!(routes.contains(&("/ready".into(), "Ready".into())));
    assert!(routes.contains(&("/users".into(), "Users".into())));
    assert!(routes.contains(&("/items".into(), "CreateItem".into())));
    assert!(routes.contains(&("/ping".into(), "Ping".into())));
    assert!(routes.contains(&("/status".into(), "Status".into())));
}

#[test]
fn computed_http_pattern_is_not_a_route() {
    let source = r#"
func Register(pattern string) {
    http.Handle(pattern, Health)
}
"#;
    assert!(extract_http_routes(source).is_empty());
}

#[test]
fn asynq_task_handle_func_is_not_a_route() {
    let source = r#"
mux.HandleFunc("mail:welcome", HandleWelcome)
"#;
    assert!(extract_http_routes(source).is_empty());
}

#[test]
fn comment_route_examples_are_not_routes() {
    let source = crate::codebase::lang_frontends::strip::strip_comments_keep_strings(
        r#"
// http.HandleFunc("/docs-example", Hidden)
http.HandleFunc("/health", Health)
"#,
    );
    assert_eq!(
        extract_http_routes(&source),
        vec![("/health".into(), "Health".into())]
    );
}

#[test]
fn chi_route_mount_group_and_servemux_methods_extract() {
    let source = r#"
package p
import (
    "net/http"
    "github.com/go-chi/chi/v5"
)
func subRouter() chi.Router {
    s := chi.NewRouter()
    s.Get("/ping", Ping)
    return s
}
func Register() {
    r := chi.NewRouter()
    r.Route("/api", func(r chi.Router) {
        r.Post("/orders", CreateOrder)
        r.Delete("/orders", DeleteOrder)
    })
    r.Mount("/sub", subRouter())
    mux := http.NewServeMux()
    mux.HandleFunc("PUT /items", PutItem)
}
"#;
    let routes = extract_http_routes(source);
    assert!(
        routes.contains(&("/api/orders".into(), "CreateOrder".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/api/orders".into(), "DeleteOrder".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/sub/ping".into(), "Ping".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/items".into(), "PutItem".into())),
        "{routes:?}"
    );
}

#[test]
fn mount_local_var_and_helper_call_extract_prefixed_routes() {
    let source = r#"
package p
import "github.com/go-chi/chi/v5"
func attach(r chi.Router) {
    r.Get("/attached", Attached)
}
func Register() {
    r := chi.NewRouter()
    sub := chi.NewRouter()
    sub.Get("/ping", Ping)
    r.Mount("/internal", sub)
    attach(r)
}
"#;
    let routes = extract_http_routes(source);
    assert!(
        routes.contains(&("/internal/ping".into(), "Ping".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/attached".into(), "Attached".into())),
        "{routes:?}"
    );
}

#[test]
fn empty_child_path_keeps_group_root() {
    let routes = extract_http_routes(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/server-routes/group-root/go/routes.go"
    )));
    assert_eq!(
        routes,
        [
            "/items/:id",
            "/public/available",
            "/stock/bins",
            "/v1/items/recent",
            "/v1/private/available",
        ]
        .map(|path| (path.to_owned(), "ListBins".into()))
    );
}

#[test]
fn gin_interface_parameters_and_fields_have_unknown_mounts() {
    let routes = extract_http_routes(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/server-routes/group-root/go/fields.go"
    )));
    assert_eq!(routes, [("/search".into(), "Show".into())]);
}
