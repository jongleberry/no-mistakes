use super::extract_http_routes;

#[test]
fn map_get_and_http_get_literals_extract_handlers() {
    let routes = extract_http_routes(
        r#"
app.MapGet("/users", ListUsers);
app.MapPost("/users", UserHandlers.CreateUser);
[HttpGet("orders/{id}")]
public Task<IActionResult> GetOrder(int id) => Task.FromResult<IActionResult>(null);
[Microsoft.AspNetCore.Mvc.HttpGet("/prefixed")]
public IActionResult Prefixed() => Ok();
[HttpPost("/orders")]
public IActionResult CreateOrder() => Ok();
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
    let source = super::super::csharp_strip::strip_comments_keep_strings(
        r#"
// app.MapGet("/docs", Hidden);
app.MapGet("/users", ListUsers);
var unused = "not a \"route\"";
"#,
    );
    assert_eq!(
        extract_http_routes(&source),
        vec![("/users".into(), "ListUsers".into())]
    );
}

#[test]
fn generic_dotnet_clients_match_optional_and_catch_all_routes() {
    use crate::codebase::lang_frontends::{extract_dotnet, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher;

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/Reports.cs"
    ));
    let clients = extract_dotnet(source);
    assert_eq!(
        clients,
        [
            "/files",
            "/files/monthly/report.csv",
            "/reports",
            "/reports/42"
        ]
    );
    let routes: Vec<_> = super::extract_http_routes(source)
        .into_iter()
        .map(|(route, _)| normalize_route_pattern(&route))
        .collect();
    assert_eq!(
        routes,
        [
            "/complex/:name",
            "/files/**",
            "/folders/:folder?/**",
            "/reports/:id?"
        ]
    );
    for (path, pattern) in clients
        .iter()
        .zip([&routes[1], &routes[1], &routes[3], &routes[3]])
    {
        assert!(matcher::matches(path, pattern), "{path} and {pattern}");
    }
    assert!(matcher::matches("/folders", &routes[2]));
    assert!(matcher::matches("/folders/monthly/report.csv", &routes[2]));
    assert!(matcher::matches("/complex/report", &routes[0]));
    assert!(!matcher::matches("/complex", &routes[0]));
    assert!(!matcher::matches("/reports/42/extra", &routes[3]));
}
