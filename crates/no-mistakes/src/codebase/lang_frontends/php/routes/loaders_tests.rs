use super::*;
use crate::codebase::lang_frontends::{LangFactMap, NativeRouteFact};
use std::path::Path;

fn yaml_parse(
    source: &str,
) -> Result<
    crate::codebase::yaml_document::Document,
    crate::codebase::yaml_document::SingleDocumentError,
> {
    if source.trim().is_empty() {
        return Ok(crate::codebase::yaml_document::Document::empty());
    }
    crate::codebase::yaml_document::Document::parse_single_with_scalars(source)
}

#[test]
fn loader_maps_preserve_unknown_prefixes_and_directory_scope() {
    let root = Path::new("app");
    let dir = Path::new("app/config");
    let mut loads = vec![];
    let source = r#"<?php
    return Routes::config([
        'all' => ['resource'=>'routing.controllers', 'prefix'=>'/{locale}'],
        'dynamic' => ['resource'=>'../src/Admin/', 'type'=>'attribute','prefix'=>$dynamic],
        'other' => ['resource'=>'../src/User/', 'type'=>'attribute','prefix'=>'/user'],
    ]);
    "#;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    php(tree.root_node(), source, root, dir, &mut loads);
    let document = yaml_parse(
        r#"
when@dev:
  admin:
    resource: { path: ../src/Admin/, namespace: App }
    type: attribute
    prefix: /admin
  dynamic:
    resource: ../src/Admin/
    prefix: '%prefix%'
  ignored:
    resource: '@DebugBundle/routes.xml'
    prefix: /debug
"#,
    )
    .unwrap();
    yaml_imports::yaml(&document, root, dir, &mut loads);
    let registration = root.join("config/routes.yaml");
    for load in &mut loads {
        if load.file.as_os_str().is_empty() {
            load.file = registration.clone();
            load.line = 1;
        }
    }
    let mut facts = LangFactMap::default();
    facts.files.insert(
        registration.clone(),
        LangFileFacts {
            path: registration.clone(),
            ..Default::default()
        },
    );
    for name in ["Admin", "User"] {
        let path = root.join("src").join(name).join("Ping.php");
        facts.files.insert(
            path.clone(),
            LangFileFacts {
                path,
                routes: vec![NativeRouteFact {
                    path: "/ping".into(),
                    method: "GET".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
    }
    link(&mut facts, vec![loads]);
    let paths = |name: &str| {
        facts.files[&root.join("src").join(name).join("Ping.php")]
            .routes
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>()
    };
    let registration_facts = &facts.files[&registration];
    assert_eq!(registration_facts.route_diagnostics.len(), 1);
    assert!(registration_facts
        .mount_handlers
        .values()
        .flatten()
        .any(|(handler, _)| handler.ends_with("Admin/Ping.php")));
    assert_eq!(paths("Admin"), ["/admin/ping", "/ping", "/{locale}/ping"]);
    assert_eq!(paths("User"), ["/user/ping", "/{locale}/ping"]);
}

#[test]
fn unreadable_php_import_resources_and_config_maps_fall_back_to_local_routes() {
    let root = Path::new("app");
    let dir = Path::new("app/config");
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .unwrap();
    let mut parse = |source: &str| {
        let tree = parser.parse(source, None).unwrap();
        let mut loads = vec![];
        php(tree.root_node(), source, root, dir, &mut loads);
        loads
    };

    for source in [
        "<?php $routes->import($controllerDir)->prefix('/api');",
        "<?php return Routes::config($map);",
    ] {
        let loads = parse(source);
        assert_eq!(loads.len(), 1, "{source}");
        assert_eq!(loads[0].directory, root);
        assert_eq!(loads[0].prefix, None, "{source}");
        assert!(loads[0].emit_diagnostic, "{source}");
        assert_eq!(loads[0].line, 1, "{source}");
    }
    assert!(parse("<?php $routes->import($controllerDir, 'xml');").is_empty());

    let loads = parse(
        "<?php return Routes::config(['when@test' => ['local' => ['resource' => $controllerDir, 'prefix' => '/api']]]);",
    );
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].directory, root);
    assert_eq!(loads[0].prefix, None);
    assert!(loads[0].emit_diagnostic);
}

#[test]
fn untyped_nonscalar_yaml_resources_fall_back_to_local_routes() {
    let document = yaml_parse(
        r#"
local:
  resource:
    dynamic: true
  prefix: /api
"#,
    )
    .unwrap();
    let mut loads = vec![];
    yaml_imports::yaml(
        &document,
        Path::new("app"),
        Path::new("app/config"),
        &mut loads,
    );
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].directory, Path::new("app"));
    assert_eq!(loads[0].prefix, None);
    assert!(loads[0].emit_diagnostic);
    assert_eq!(loads[0].line, 2);
}

#[test]
fn php_path_strings_preserve_unknown_escapes_and_decode_known_ones() {
    let source = r#"<?php "/\d/\n\r\t\v\e\f\\\"\$\x41\101\u{41}\`"; "/$dynamic";"#;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let paths = children(tree.root_node())
        .filter(|node| node.kind() == "expression_statement")
        .map(|node| super::super::strings::decode(children(node).next().unwrap(), source))
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [Some("/\\d/\n\r\t\x0b\x1b\x0c\\\"$AAA\\`".into()), None]
    );
}

#[test]
fn symfony_yaml_imports_read_merged_fields() {
    let document = yaml_parse(
        r#"
template: &template
  type: attribute
admin:
  <<: *template
  resource: '@App/Controller'
  prefix: '%prefix%'
"#,
    )
    .unwrap();
    let mut loads = vec![];
    yaml_imports::yaml(
        &document,
        Path::new("app"),
        Path::new("app/config"),
        &mut loads,
    );
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].prefix, None);
    assert_eq!(loads[0].line, 4);
}

#[test]
fn empty_symfony_yaml_is_not_a_parse_error_and_multiple_documents_use_their_line() {
    let root = Path::new("app").to_path_buf();
    let path = root.join("config/routes.yaml");
    let mut file = LangFileFacts {
        path: path.clone(),
        ..Default::default()
    };
    let (loads, _) = yaml_file(&mut file, "# comment only\n", std::slice::from_ref(&root));
    assert!(loads.is_empty());
    assert!(file.route_diagnostics.is_empty());

    let mut file = LangFileFacts {
        path,
        ..Default::default()
    };
    let (loads, _) = yaml_file(&mut file, "first: {}\n---\nsecond: {}\n", &[root]);
    assert_eq!(loads.len(), 1);
    assert_eq!(file.route_diagnostics.len(), 1);
    assert_eq!(file.route_diagnostics[0].0, 3);
}
