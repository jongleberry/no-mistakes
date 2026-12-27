use super::*;

#[test]
fn flask_and_fastapi_literal_decorators_extract_handlers() {
    let source = r#"
@app.route("/users")
def users():
    return []

@bp.get("/ping")
def ping():
    return "ok"

@router.post("/items")
async def create_item():
    return {}
"#;
    let routes = decorators(source);
    assert!(routes.contains(&("/users".into(), "users".into())));
    assert!(routes.contains(&("/ping".into(), "ping".into())));
    assert!(routes.contains(&("/items".into(), "create_item".into())));
}

#[test]
fn docstring_decorator_examples_are_not_routes() {
    let source = r#"
def example():
    """
    @app.route("/docs-example")
    def docs_example():
        return []
    """
    return None

@app.route("/users")
def users():
    return []
"#;
    let routes = decorators(source);
    assert_eq!(routes, vec![("/users".into(), "users".into())]);
    assert!(!routes
        .iter()
        .any(|(route, handler)| route == "/docs-example" || handler == "docs_example"));
}

#[test]
fn computed_flask_path_is_not_a_route() {
    let source = r#"
prefix = "/api"
@app.route(prefix + "/users")
def users():
    return []
"#;
    assert!(decorators(source).is_empty());
}

#[test]
fn django_path_still_extracts() {
    let source = r#"
urlpatterns = [
    path("users/", views.user_list),
]
"#;
    let tree = crate::codebase::ts_source::parse_python(source).unwrap();
    let parsed = read(&tree, source);
    assert_eq!(parsed.routes[0].path, "users/");
    assert_eq!(parsed.routes[0].handler, "views.user_list");
}
