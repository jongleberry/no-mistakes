use super::extract_http_routes;

#[test]
fn definition_heads_are_skipped_and_block_bodies_are_walked() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/phoenix-nested-resources/lib/my_app_web/router.ex"
    ));
    let routes = extract_http_routes(source);
    let paths: Vec<_> = routes.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/after-inline",
            "/api/after-nested",
            "/definition-body",
            "/health"
        ]
    );
}

#[test]
fn comments_do_not_count_as_phoenix_call_arguments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/router.ex"
    ));
    let routes = extract_http_routes(source);
    assert_eq!(routes.len(), 8, "{routes:?}");
    assert!(routes.contains(&("/api/health".into(), "HealthController.index".into())));
    assert!(routes.contains(&("/api/teams/:id".into(), "TeamController.show".into())));
}

#[test]
fn keyword_definition_walks_only_the_do_body() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/keyword-definition.ex"
    ));
    assert_eq!(
        extract_http_routes(source),
        [("/health".into(), "HealthController.index".into())]
    );
}

#[test]
fn incomplete_scope_boundaries_ignore_comments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/incomplete-scope.ex"
    ));
    assert_eq!(
        extract_http_routes(source),
        [("/api/ready".into(), "ReadyController.show".into())]
    );
}

#[test]
fn unrelated_error_does_not_hide_bare_resources() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/unrelated-error.ex"
    ));
    let routes = extract_http_routes(source);
    assert_eq!(routes.len(), 8, "{routes:?}");
    assert!(routes.contains(&("/users/:id".into(), "UserController.show".into())));
    assert!(routes.contains(&("/after".into(), "HealthController.index".into())));
}
