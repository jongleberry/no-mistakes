use super::super::Names;
use super::read;

fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let tree = ruff_python_parser::parse_module(source).unwrap();
    let mut scope = Names::read(
        tree.syntax(),
        std::path::Path::new("api.py"),
        None,
        None,
        source,
        Default::default(),
    );
    super::local_routes(Some(&mut scope))
        .into_iter()
        .map(|r| (r.path, r.handler))
        .collect()
}

#[test]
fn flask_and_fastapi_literal_decorators_extract_handlers() {
    let source = r#"
from flask import Flask, Blueprint
from fastapi import APIRouter
app = Flask(__name__)
bp = Blueprint("bp", __name__)
router = APIRouter()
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
    let routes = extract_http_routes(source);
    assert!(routes.contains(&("/users".into(), "users".into())));
    assert!(routes.contains(&("/ping".into(), "ping".into())));
    assert!(routes.contains(&("/items".into(), "create_item".into())));
}

#[test]
fn docstring_decorator_examples_are_not_routes() {
    let source = r#"
from flask import Flask
app = Flask(__name__)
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
    let routes = extract_http_routes(source);
    assert_eq!(routes, vec![("/users".into(), "users".into())]);
    assert!(!routes
        .iter()
        .any(|(route, handler)| route == "/docs-example" || handler == "docs_example"));
}

#[test]
fn computed_flask_path_uses_local_prefix() {
    let source = r#"
from flask import Flask
app = Flask(__name__)
prefix = "/api"
@app.route(prefix + "/users")
def users():
    return []
"#;
    assert_eq!(
        extract_http_routes(source),
        [("/api/users".into(), "users".into())]
    );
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

#[test]
fn patch_spelling_and_path_alone_do_not_establish_routes() {
    let source = include_str!("../../../../../test-cases/codebase-analysis/python-call-targets/fixture/tests/test_decorators.py");
    assert!(extract_http_routes(source).is_empty());
}
