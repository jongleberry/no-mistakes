fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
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
public class Users {
  @GetMapping("/users")
  public Object listUsers() { return null; }
  @PostMapping(path = "users")
  @ResponseBody
  public Object createUser() { return null; }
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
public class Users {
  @GetMapping("/ok")
  Object ok() { return null; }
}
"#,
    );
    assert!(routes.contains(&("/ok".into(), "ok".into())));
}

#[test]
fn computed_and_empty_mappings_are_skipped() {
    let routes = extract_http_routes(
        r#"
public class Computed {
  @GetMapping(PREFIX)
  public Object hidden() { return null; }
  @GetMapping
  public Object empty() { return null; }
  @GetMapping(path = "/users", produces = "application/json")
  public Object extra() { return null; }
}
"#,
    );
    assert_eq!(routes, [("/users".into(), "extra".into())]);
}

#[test]
fn spring_paths_stay_with_their_declaring_class() {
    let routes = extract_http_routes(
        r#"
@RequestMapping(path = {"/api", "/v2"}, headers = "x")
class Users {
    @GetMapping Object all() { return null; }
    @PostMapping(value = {"a", "b"}) Object add() { return null; }
}
@RequestMapping(Paths.ROOT)
class Dynamic {
    @GetMapping("/hidden") Object hidden() { return null; }
}
interface Other {
    @DeleteMapping("/other") void remove();
}
"#,
    );
    let paths: Vec<_> = routes.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        ["/api", "/api/a", "/api/b", "/other", "/v2", "/v2/a", "/v2/b"]
    );
}
