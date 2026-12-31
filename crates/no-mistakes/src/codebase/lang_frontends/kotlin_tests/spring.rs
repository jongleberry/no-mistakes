fn extract_http_file(source: &str) -> super::super::super::facts::LangFileFacts {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let mut file = super::super::super::facts::LangFileFacts::default();
    super::super::super::http_routes::spring(tree.root_node(), source, &mut file);
    file
}

fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    extract_http_file(source).route_handlers
}

#[test]
fn spring_literals_combine_class_prefix_and_method_path() {
    let routes = extract_http_routes(
        r#"
@RequestMapping("/api")
class Users {
  @GetMapping("/users")
  fun listUsers(): Any = null
  @PostMapping(path = "users")
  @ResponseBody
  fun createUser(): Any = null
}
"#,
    );
    assert!(routes.contains(&("/api/users".into(), "listUsers".into())));
    assert!(routes.contains(&("/api/users".into(), "createUser".into())));
}

#[test]
fn package_private_handlers_extract() {
    let routes = extract_http_routes(
        r#"
class Users {
  @GetMapping("/ok")
  fun ok(): Any = null
}
"#,
    );
    assert!(routes.contains(&("/ok".into(), "ok".into())));
}

#[test]
fn computed_and_empty_mappings_are_skipped() {
    let routes = extract_http_routes(
        r#"
class Computed {
  @GetMapping(PREFIX)
  fun hidden(): Any = null
  @GetMapping
  fun empty(): Any = null
  @GetMapping(path = "/users", produces = "application/json")
  fun extra(): Any = null
}
"#,
    );
    assert_eq!(routes, [("/users".into(), "extra".into())]);
}

#[test]
fn spring_kotlin_method_arrays_keep_literal_paths() {
    let routes = extract_http_routes(
        r#"
@RequestMapping("/clinic")
class Vets {
    @RequestMapping(method = [RequestMethod.GET, RequestMethod.HEAD], path = ["a","b"])
    fun list() = Unit
    @Deprecated("/$dynamic")
    fun dynamic() = Unit
}
"#,
    );
    assert_eq!(
        routes,
        [
            ("/clinic/a".into(), "list".into()),
            ("/clinic/b".into(), "list".into())
        ]
    );
}

#[test]
fn spring_kotlin_feign_interfaces_do_not_create_prefix_gaps() {
    let file = extract_http_file(
        r#"
@FeignClient(name = "visits")
@RequestMapping(Paths.CLIENT)
interface VisitsClient {
  @GetMapping("/client-visits")
  fun listClient(): Any
}
"#,
    );
    assert!(
        file.route_diagnostics
            .iter()
            .all(|(_, message)| message != "Spring mapping path is not a literal"),
        "{:?}",
        file.route_diagnostics
    );
    assert!(file.mount_handlers.is_empty(), "{:?}", file.mount_handlers);
}

#[test]
fn spring_kotlin_detached_feign_interfaces_do_not_create_prefix_gaps() {
    let file = extract_http_file(
        r#"
val CLIENT_NAME = "visits"
@FeignClient("visits")
@RequestMapping(Paths.CLIENT)
interface DetachedVisitsClient {
  @RequestMapping(method = [RequestMethod.GET], path = ["/detached-visits"])
  fun listDetached(): Any
  @Deprecated("/$dynamic")
  fun dynamic(): Any
}
"#,
    );
    assert!(
        file.route_diagnostics
            .iter()
            .all(|(_, message)| message != "Spring mapping path is not a literal"),
        "{:?}",
        file.route_diagnostics
    );
    assert!(file.mount_handlers.is_empty(), "{:?}", file.mount_handlers);
}

#[test]
fn spring_kotlin_bare_methods_keep_mount_only_handlers() {
    let file = extract_http_file(
        r#"
@RequestMapping(Paths.API)
class Visits {
  @GetMapping
  fun root() = Unit
}
"#,
    );
    assert!(file.route_handlers.is_empty(), "{:?}", file.route_handlers);
    let handlers = file
        .mount_handlers
        .values()
        .flatten()
        .map(|(_, route)| {
            (
                route.handler.as_str(),
                route.path.as_str(),
                route.method.as_str(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(handlers, [("root", "", "GET")]);
}

#[test]
fn spring_kotlin_detached_bare_methods_keep_mount_only_handlers() {
    let file = extract_http_file(
        r#"
val API = "api"
@Deprecated("example")
@RequestMapping(Paths.API)
class Visits {
  @GetMapping
  fun root() = Unit
}
"#,
    );
    assert!(
        file.route_diagnostics
            .iter()
            .any(|(_, message)| message == "Spring mapping path is not a literal"),
        "{:?}",
        file.route_diagnostics
    );
    assert!(file.route_handlers.is_empty(), "{:?}", file.route_handlers);
    let handlers = file
        .mount_handlers
        .values()
        .flatten()
        .map(|(_, route)| (route.handler.as_str(), route.path.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(handlers, [("root", "")]);
}

#[test]
fn spring_kotlin_prefix_arrays_keep_an_unprefixed_unknown_alternative() {
    let file = extract_http_file(
        r#"
@RequestMapping(["/known", Paths.API])
class Alternative {
  @GetMapping("/items")
  fun items() = Unit
}
"#,
    );
    let mut routes = file
        .routes
        .iter()
        .map(|route| route.path.as_str())
        .collect::<Vec<_>>();
    routes.sort_unstable();
    assert_eq!(routes, ["/items", "/known/items"]);
}
