use super::{parse_config, parse_flat};
use crate::codebase::ts_source::facts::router::{Config, Directory, Flat};
use oxc_ast::ast::Statement;
use std::path::Path;

fn with_default_expr(source: &str, f: impl FnOnce(&oxc_ast::ast::Expression<'_>)) {
    crate::ast::with_program(Path::new("config.ts"), source, |program, _| {
        let stmt = program.body.first().unwrap();
        let Statement::ExportDefaultDeclaration(decl) = stmt else {
            panic!("expected default export");
        };
        f(decl.declaration.as_expression().unwrap());
    })
    .unwrap();
}

#[test]
fn parse_flat_covers_invalid_and_dynamic_options() {
    for src in [
        "export default factory()",
        "export default { ...base }",
        "export default { [key]: 'x' }",
        "export default { rootDirectory: dir }",
        "export default { ignoredRouteFiles: patterns }",
    ] {
        with_default_expr(src, |expr| {
            let mut flat = Flat::default();
            assert!(parse_flat(expr, &mut flat), "{src}");
        });
    }
    with_default_expr(
        "export default { rootDirectory: 'pages', ignoredRouteFiles: ['**/*.test.ts'] }",
        |expr| {
            let mut flat = Flat::default();
            assert!(!parse_flat(expr, &mut flat));
            assert_eq!(flat.root.as_deref(), Some("pages"));
            assert_eq!(flat.ignored, vec!["**/*.test.ts"]);
        },
    );
}

#[test]
fn parse_config_covers_edge_cases() {
    for (src, expect_unknown_dir) in [
        ("export default config", true),
        ("export default { [key]: 1 }", true),
        ("export default { appDirectory: dir }", true),
        ("export default { rootDirectory: dir }", false),
        ("export default { ignoredRouteFiles: patterns }", false),
        ("export default { future: futureFlags }", false),
        ("export default { future: { ...base } }", false),
        ("export default { future: { [key]: true } }", false),
        ("export default { future: { v3_routeConfig: flag } }", false),
    ] {
        with_default_expr(src, |expr| {
            let mut flat = Flat::default();
            let mut config = Config::default();
            parse_config(expr, &mut flat, &mut config);
            assert!(config.incomplete, "{src}");
            assert_eq!(
                config.directory == Directory::Unknown,
                expect_unknown_dir,
                "{src}"
            );
        });
    }
    with_default_expr(
        "export default { ...base, rootDirectory: 'pages', appDirectory: 'web', ignoredRouteFiles: ['a'], presets: [], future: { v3_routeConfig: true } }",
        |expr| {
            let mut flat = Flat::default();
            let mut config = Config::default();
            parse_config(expr, &mut flat, &mut config);
            assert!(config.incomplete);
            assert_eq!(config.directory, Directory::Known("web".into()));
            assert_eq!(flat.root.as_deref(), Some("pages"));
            assert_eq!(flat.ignored, vec!["a"]);
            assert!(config.route_config);
        },
    );
}
