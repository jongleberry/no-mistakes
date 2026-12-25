use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::playwright_config::parse::parse_from_path;
use crate::playwright::playwright_config::{load_selected, GraphProjects, PlaywrightConfig};
use std::path::{Path, PathBuf};

type Settings<'a> = (Option<&'a str>, Option<&'a str>);

const ROOT: Settings<'static> = (Some("http://localhost:3000"), Some("data-cy"));
const OWN: Settings<'static> = (Some("http://localhost:4000"), Some("data-own"));
const UNKNOWN: Settings<'static> = (None, None);

fn fixture_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-device-descriptors/fixture"),
    )
}

fn assert_settings(config: &PlaywrightConfig, expected: &[(&str, Settings<'_>)]) {
    let actual: Vec<_> = config
        .projects
        .iter()
        .map(|project| {
            (
                project.name.as_deref().unwrap_or_default(),
                (
                    project.base_url.as_deref(),
                    project.test_id_attribute.as_deref(),
                ),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

/// An inline project list, read by the standalone parser.
fn standalone(config: &str) -> PlaywrightConfig {
    let root = fixture_root();
    let path = root.join(config);
    let source = std::fs::read_to_string(&path).unwrap();
    parse_from_path(&source, &path, &root).unwrap()
}

/// Any project list, read by the loader that the graph and test plans use.
fn loaded(config: &str) -> PlaywrightConfig {
    let root = fixture_root();
    let tsconfig = TsConfig::default();
    let store = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let graph = GraphProjects::new(&tsconfig, store);
    let sources = Some(&*graph.sources);
    load_selected(&root, &[config.into()], None, sources, Some(&graph)).unwrap()
}

#[test]
fn device_descriptors_keep_the_browser_settings_they_cannot_hold() {
    let forms = [
        ("spread", ROOT),
        ("direct", ROOT),
        ("static-member", ROOT),
        ("constant", ROOT),
        ("constant-object", ROOT),
        ("cast", ROOT),
        ("computed-name", ROOT),
        ("conditional", ROOT),
        ("launch-options", ROOT),
        ("own-before", OWN),
        ("own-after", OWN),
        ("own-in-condition", UNKNOWN),
        ("own-devices", UNKNOWN),
        ("whole-registry", UNKNOWN),
        ("descriptor-field", UNKNOWN),
        ("factory", UNKNOWN),
        ("factory-value", ROOT),
        ("computed-key", ROOT),
        ("computed-spread-key", UNKNOWN),
    ];
    assert_settings(&standalone("forms.config.ts"), &forms);
    assert_settings(&loaded("shared.config.ts"), &forms);
}

#[test]
fn only_a_playwright_package_provides_device_descriptors() {
    assert_settings(
        &standalone("playwright.config.ts"),
        &[("chromium", ROOT), ("firefox", ROOT)],
    );
    assert_settings(
        &standalone("aliased.config.ts"),
        &[
            ("renamed", ROOT),
            ("namespace", ROOT),
            ("namespace-other", UNKNOWN),
        ],
    );
    assert_settings(
        &standalone("commonjs.config.cjs"),
        &[
            ("destructured", ROOT),
            ("namespace", ROOT),
            ("own-devices", UNKNOWN),
        ],
    );
    assert_settings(
        &standalone("shadowed.config.ts"),
        &[("local-devices", UNKNOWN)],
    );
}
