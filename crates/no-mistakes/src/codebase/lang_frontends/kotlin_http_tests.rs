fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let mut file = super::super::facts::LangFileFacts::default();
    super::super::http_routes::spring(tree.root_node(), source, &mut file);
    file.route_handlers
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
    @GetMapping("/$dynamic")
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
