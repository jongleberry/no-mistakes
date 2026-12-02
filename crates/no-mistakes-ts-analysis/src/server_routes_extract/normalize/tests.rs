use super::*;

#[test]
fn normalizes_params_and_joins_prefixes() {
    assert_eq!(normalize_route("/api/v1/users/:id"), "/api/v1/users/*");
    assert_eq!(
        normalize_route_for_matching("/api/v1/users/:id"),
        "/api/v1/users/:id"
    );
    assert_eq!(
        normalize_route_for_matching("/api/v1/users/:id/orders"),
        "/api/v1/users/:id/orders"
    );
    assert_eq!(normalize_route_for_matching("/api/files/*"), "/api/files/*");
    assert_eq!(normalize_route("/files/{/*path}"), "/files/**");
    assert_eq!(normalize_route_for_matching("/files/{/*path}"), "/files/**");
    assert_eq!(join_paths("/api", "/users"), "/api/users");
    assert_eq!(join_paths("/api/", "users/"), "/api/users");
}

#[test]
fn preserves_optional_parameters_when_joining_and_normalizing_routes() {
    let path = join_paths_for_matching("/api/:version?", "users/:id?/");
    assert_eq!(path, "/api/:version?/users/:id?");
    assert_eq!(normalize_route_for_matching(&path), path);
    assert_eq!(normalize_route(&path), "/api/*");
    assert_eq!(join_paths("/api/:version?", "users/:id?/"), "/api/:version");
}
