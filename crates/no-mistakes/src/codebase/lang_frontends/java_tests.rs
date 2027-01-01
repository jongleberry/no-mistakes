use super::{collect_java_facts, extract_java_imports, java_package_re, jvm};
use std::path::PathBuf;

#[test]
fn package_and_exact_imports_extract() {
    let source = r#"
package com.example;
import com.example.User;
import com.example.util.*;
import static java.util.List.of;
"#;
    assert_eq!(
        jvm::extract_package(source, java_package_re()).as_deref(),
        Some("com.example")
    );
    assert_eq!(extract_java_imports(source), vec!["com.example.User"]);
}

#[test]
fn primary_type_prefers_filename_over_nested_builder() {
    assert_eq!(
        jvm::primary_type(&["Builder".into(), "Widget".into()], Some("Widget")).as_deref(),
        Some("Widget")
    );
}

#[test]
fn string_literal_imports_are_skipped() {
    let source = r#"
public class App {
  String s = """
import com.example.User;
""";
}
"#;
    let symbols = crate::codebase::lang_frontends::strip::mask_strings(source);
    assert!(extract_java_imports(&symbols).is_empty());
}

#[test]
fn java_collects_package_imports_and_spring_routes() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lang-frontends/java-spring"),
    );
    let repo = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&repo)
        .into_iter()
        .map(|path| {
            let absolute = if path.is_absolute() {
                path
            } else {
                repo.join(path)
            };
            crate::codebase::ts_resolver::normalize_path(&absolute)
        })
        .filter(|path| path.starts_with(&root))
        .collect::<Vec<_>>();
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let facts = collect_java_facts(&root, &files, &[".".into()], &store);
    let app = facts
        .files
        .values()
        .find(|file| file.path.ends_with("App.java"))
        .expect("app");
    assert!(app
        .imports
        .iter()
        .any(|import| import == "com.example.User"));
    assert_eq!(app.module.as_deref(), Some("com.example.App"));
    let users = facts
        .files
        .values()
        .find(|file| file.path.ends_with("Users.java"))
        .expect("users");
    assert!(users
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/api/users" && handler == "listUsers"));
    assert!(users
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/api/users" && handler == "createUser"));
    let computed = facts
        .files
        .values()
        .find(|file| file.path.ends_with("Computed.java"))
        .expect("computed");
    assert!(computed.route_handlers.is_empty());
    assert!(facts
        .files
        .values()
        .all(|file| { file.queue_enqueues.is_empty() && file.queue_workers.is_empty() }));
}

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
        ["/api", "/api/a", "/api/b", "/hidden", "/other", "/v2", "/v2/a", "/v2/b"]
    );
}
