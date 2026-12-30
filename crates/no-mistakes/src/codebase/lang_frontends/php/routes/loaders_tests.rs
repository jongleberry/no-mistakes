use super::*;
use std::path::Path;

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
    let data: Value = serde_yaml::from_str(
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
    yaml(&data, root, dir, &mut loads);
    let mut facts = LangFactMap::default();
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
        let file = &facts.files[&root.join("src").join(name).join("Ping.php")];
        assert_eq!(file.route_diagnostics.is_empty(), name == "User");
        file.routes
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths("Admin"), ["/admin/ping", "/ping", "/{locale}/ping"]);
    assert_eq!(paths("User"), ["/user/ping", "/{locale}/ping"]);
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
