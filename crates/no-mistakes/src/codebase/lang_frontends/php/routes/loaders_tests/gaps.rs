use super::super::{php, yaml_imports};
use super::yaml_parse;
use std::path::Path;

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
