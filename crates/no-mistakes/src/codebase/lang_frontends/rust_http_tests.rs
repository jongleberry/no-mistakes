use crate::codebase::lang_frontends::strip::strip_comments_keep_strings;

fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let Ok(parsed) = syn::parse_file(source) else {
        return Vec::new();
    };
    crate::codebase::lang_frontends::route_pairs_from_facts(&super::extract_from_file(&parsed))
}

#[test]
fn axum_actix_and_rocket_literals_extract_handlers() {
    let source = r#"
fn register(router: Router) {
    router
        .route("/users", get(list_users))
        .route("/items", post(crate::items::create_item));
    web::resource("/ready").route(web::get().to(ready));
}
#[get("/health")]
pub async fn health() {}
#[post("/ping")]
fn ping() {}
"#;
    let routes = extract_http_routes(source);
    assert!(routes.contains(&("/users".into(), "list_users".into())));
    assert!(routes.contains(&("/items".into(), "create_item".into())));
    assert!(routes.contains(&("/ready".into(), "ready".into())));
    assert!(routes.contains(&("/health".into(), "health".into())));
    assert!(routes.contains(&("/ping".into(), "ping".into())));
}

#[test]
fn actix_whitespace_and_repeated_routes_extract() {
    let source = r#"
fn register() {
    web::resource("/ready")
        .route(web::get().to(ready))
        .route(web::post().to(create));
}
#[actix_web::get("/health")]
async fn health() {}
#[options("/ping")]
fn ping() {}
"#;
    let routes = extract_http_routes(source);
    assert!(routes.contains(&("/ready".into(), "ready".into())));
    assert!(routes.contains(&("/ready".into(), "create".into())));
    assert!(routes.contains(&("/health".into(), "health".into())));
    assert!(routes.contains(&("/ping".into(), "ping".into())));
}

#[test]
fn computed_and_chained_axum_routes_are_non_edges() {
    let source = r#"
fn register(router: Router, path: &str, prefix: &str) {
    router.route(path, get(list_users));
    router.route("/x", get(a).post(b));
    web::resource(prefix).route(web::get().to(ready));
}
#[get(prefix)]
pub async fn hidden() {}
"#;
    assert!(extract_http_routes(source).is_empty());
}

#[test]
fn comment_route_examples_are_not_routes() {
    let source = strip_comments_keep_strings(
        r#"
fn register(router: Router) {
    // .route("/docs-example", get(hidden))
    router.route("/users", get(list_users));
}
"#,
    );
    assert_eq!(
        extract_http_routes(&source),
        vec![("/users".into(), "list_users".into())]
    );
}

#[test]
fn axum_nest_merge_and_actix_scope_service_extract_prefixed_routes() {
    let source = r#"
#[get("/ping")]
async fn ping() {}
fn api_router() -> Router {
    Router::new().route("/users", get(list_users))
}
fn extra_router() -> Router {
    Router::new().route("/health", get(health))
}
fn app() -> Router {
    Router::new()
        .nest("/api", api_router())
        .merge(extra_router())
}
fn actix(cfg: &mut web::ServiceConfig) {
    cfg.service(web::scope("/v1").service(ping).route("/items", web::get().to(list_items)));
}
"#;
    let routes = extract_http_routes(source);
    assert!(
        routes.contains(&("/api/users".into(), "list_users".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/health".into(), "health".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/v1/ping".into(), "ping".into())),
        "{routes:?}"
    );
    assert!(
        routes.contains(&("/v1/items".into(), "list_items".into())),
        "{routes:?}"
    );
}

#[test]
fn empty_child_path_keeps_group_root() {
    let routes = extract_http_routes(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/lang-frontends/group-root/rust/src/lib.rs"
    )));
    assert_eq!(routes, [("/stock/shelves".into(), "add_shelf".into())]);
}
