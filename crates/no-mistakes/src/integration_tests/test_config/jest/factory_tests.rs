use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::Framework;
use std::path::Path;

#[test]
fn node_modules_factories_are_not_followed() {
    let root = Path::new("/repo");
    let catalog = TsConfigCatalog::forced(
        root,
        TsConfig {
            dir: root.to_path_buf(),
            paths: Vec::new(),
            paths_dir: root.to_path_buf(),
            base_url: None,
        },
        None,
    );
    let path = root.join("jest.config.js");

    for (source, visible, expected_len) in [
        (
            r#"const createJestConfig = require("next/jest")({ dir: "./" }); module.exports = createJestConfig({});"#,
            &["node_modules/next/jest.js", "src/app.test.js"][..],
            1,
        ),
        (
            r#"const { createDefaultPreset } = require("ts-jest"); module.exports = createDefaultPreset({});"#,
            &["node_modules/ts-jest/index.js", "src/app.test.js"][..],
            1,
        ),
        (
            r#"const { getJestProjects } = require("@nx/jest"); module.exports = { projects: getJestProjects() };"#,
            &["node_modules/@nx/jest/index.js", "src/app.test.js"][..],
            1,
        ),
    ] {
        let files: crate::fx::PathSet = visible.iter().map(|rel| root.join(rel)).collect();
        let resolver = ScopedImportResolver::from_visible(&catalog, &files);
        let input = ConfigProjectInput {
            root,
            framework: Framework::Jest,
            raw: "jest.config.js",
            path: &path,
            source,
            config_dir: root,
            resolver: &resolver,
        };
        let projects = super::parse_config_input(&input, Some(&files)).unwrap();
        assert_eq!(projects.len(), expected_len, "{source}");
        for project in projects {
            let imported = project
                .run_config
                .as_ref()
                .map(|rc| rc.imported_configs().to_vec())
                .unwrap_or_default();
            assert!(
                imported.is_empty(),
                "node_modules factory should not be tracked as imported config: {source} -> {imported:?}"
            );
        }
    }
}

#[path = "factory_coverage_tests.rs"]
mod coverage;
