fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let Some(tree) = super::parse_csharp(source) else {
        return Vec::new();
    };
    crate::codebase::lang_frontends::route_pairs_from_facts(
        &super::extract_http_route_facts_from_tree(&tree, source),
    )
}

fn extract_dotnet(source: &str) -> Vec<String> {
    let Some(tree) = super::parse_csharp(source) else {
        return Vec::new();
    };
    crate::codebase::lang_frontends::call_paths_from_facts(
        &crate::codebase::lang_frontends::extract_dotnet_facts_from_tree(&tree, source),
    )
}

#[test]
fn route_lexical_gate_covers_supported_route_forms() {
    assert!(super::may_have_route_facts(
        "app.MapGet(\"/users\", ListUsers);"
    ));
    assert!(super::may_have_route_facts("[HttpPost(\"/orders\")]"));
    assert!(!super::may_have_route_facts(
        "class Users { public void List() {} }"
    ));
}

#[test]
fn map_get_and_http_get_literals_extract_handlers() {
    let routes = extract_http_routes(
        r#"
app.MapGet("/users", ListUsers);
app.MapPost("/users", UserHandlers.CreateUser);
class OrdersController {
    [HttpGet("orders/{id}")]
    public Task<IActionResult> GetOrder(int id) => Task.FromResult<IActionResult>(null);
    [Microsoft.AspNetCore.Mvc.HttpGet("/prefixed")]
    public IActionResult Prefixed() => Ok();
    [HttpPost("/orders")]
    public IActionResult CreateOrder() => Ok();
}
"#,
    );
    assert_eq!(
        routes,
        vec![
            ("/orders".into(), "CreateOrder".into()),
            ("/orders/{id}".into(), "GetOrder".into()),
            ("/prefixed".into(), "Prefixed".into()),
            ("/users".into(), "ListUsers".into()),
            ("/users".into(), "UserHandlers.CreateUser".into()),
        ]
    );
}

#[test]
fn computed_and_empty_attribute_routes_are_skipped() {
    let routes = extract_http_routes(
        r#"
app.MapGet(path, ListUsers);
app.MapGet("/users", () => "ok");
[HttpGet]
public IActionResult Index() => Ok();
[HttpGet(Name = "named")]
public IActionResult Named() => Ok();
"#,
    );
    assert!(routes.is_empty());
}

#[test]
fn comment_map_get_examples_are_not_routes() {
    let source = r#"
// app.MapGet("/docs", Hidden);
app.MapGet("/users", ListUsers);
var unused = "not a \"route\"";
"#;
    assert_eq!(
        extract_http_routes(source),
        vec![("/users".into(), "ListUsers".into())]
    );
}

#[test]
fn verbatim_raw_and_parenthesized_string_literals_extract() {
    let source = r##"
app.MapGet(@"/verbatim", ListVerbatim);
app.MapGet(("/paren"), ListParen);
app.MapGet("""
/raw
""", ListRaw);
"##;
    assert_eq!(
        extract_http_routes(source),
        vec![
            ("/paren".into(), "ListParen".into()),
            ("/raw".into(), "ListRaw".into()),
            ("/verbatim".into(), "ListVerbatim".into()),
        ]
    );
}

#[test]
fn generic_dotnet_clients_match_optional_and_catch_all_routes() {
    use crate::codebase::lang_frontends::normalize_route_pattern;
    use crate::codebase::ts_routes::matcher;

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/Reports.cs"
    ));
    let clients = extract_dotnet(source);
    assert_eq!(
        clients,
        [
            "/constraints",
            "/constraints/aa",
            "/escaped-query",
            "/files",
            "/files/monthly/report.csv",
            "/message-query",
            "/pairs",
            "/reports",
            "/reports/42",
            "/slugs",
            "/slugs/abc"
        ]
    );
    let routes: Vec<_> = extract_http_routes(source)
        .into_iter()
        .map(|(route, _)| normalize_route_pattern(&route))
        .collect();
    assert_eq!(
        routes,
        [
            "/complex/:name",
            "/constraints/:id?",
            "/files/**",
            "/folders/:folder?/**",
            "/reports/:id?",
            "/slugs/:slug?",
        ]
    );
    for (path, pattern) in [
        ("/constraints", "/constraints/:id?"),
        ("/constraints/aa", "/constraints/:id?"),
        ("/files", "/files/**"),
        ("/files/monthly/report.csv", "/files/**"),
        ("/reports", "/reports/:id?"),
        ("/reports/42", "/reports/:id?"),
        ("/slugs", "/slugs/:slug?"),
        ("/slugs/abc", "/slugs/:slug?"),
    ] {
        assert!(matcher::matches(path, pattern), "{path} and {pattern}");
    }
    assert!(matcher::matches("/folders", "/folders/:folder?/**"));
    assert!(matcher::matches(
        "/folders/monthly/report.csv",
        "/folders/:folder?/**"
    ));
    assert!(matcher::matches("/complex/report", "/complex/:name"));
    assert!(!matcher::matches("/complex", "/complex/:name"));
    assert!(!matcher::matches("/reports/42/extra", "/reports/:id?"));
}

#[test]
fn is_csharp_file_gutted_detects_empty_recovery_and_keeps_partial_files() {
    let gutted_source = "class {";
    let gutted_tree = super::parse_csharp(gutted_source).expect("tree");
    assert!(gutted_tree.root_node().has_error());
    assert!(super::super::csharp::is_csharp_file_gutted(
        &gutted_tree,
        gutted_source
    ));

    let partial_source = "using System;\nclass Orders {}";
    let partial_tree = super::parse_csharp(partial_source).expect("tree");
    assert!(!super::super::csharp::is_csharp_file_gutted(
        &partial_tree,
        partial_source
    ));
}
