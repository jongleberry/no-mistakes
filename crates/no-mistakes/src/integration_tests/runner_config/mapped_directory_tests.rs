use super::{prepare, Framework};
use crate::config::v2::schema::{NoMistakesConfig, StringOrList, TestProjectPolicy};
use std::path::PathBuf;

#[test]
fn vitest_mapped_discovery_prepared_projects() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/vitest-mapped-discovery/fixture"),
    );
    let visible = crate::codebase::ts_source::discover_visible_paths(&root);
    let mut config = NoMistakesConfig::default();
    let vitest = &mut config.tests.vitest;
    vitest.configs = Some(StringOrList::Many(vec![
        "vite.config.ts".into(),
        "vitest.workspace.json".into(),
    ]));
    for file in ["vite.config.ts", "vitest.workspace.json"] {
        vitest.working_directories.insert(file.into(), "pkg".into());
    }
    let mut policy = TestProjectPolicy::default();
    policy
        .integration_suites
        .insert("integration".into(), Vec::new());
    vitest.projects.insert("mapped".into(), policy);
    let prepared = prepare(&root, &config, &visible, &Default::default());
    let facts = prepared.parse_all().unwrap();
    let projects = facts.projects_for(&prepared, Framework::Vitest).unwrap();
    assert_eq!(projects.len(), 3);
    let plain = projects.iter().find(|project| !project.workspace).unwrap();
    assert_eq!(plain.include, ["pkg/src/**/*.test.ts"]);
    assert_eq!(plain.exclude, ["pkg/src/skip.test.ts"]);
    assert_eq!(
        plain.additional_suites[0].include,
        ["pkg/src/**/*.bench.ts"]
    );
    let setups: Vec<_> = plain
        .vitest_setup
        .iter()
        .map(|dep| dep.resolved_path.as_deref().unwrap())
        .collect();
    assert_eq!(
        setups,
        [root.join("pkg/setup.ts"), root.join("pkg/global.ts")]
    );
    for (name, expected) in [
        ("mapped", "pkg/src/count.test.ts"),
        ("nested", "pkg/sub/src/count.test.ts"),
    ] {
        let project = projects
            .iter()
            .find(|p| p.policy_name.as_deref() == Some(name))
            .unwrap();
        assert_eq!(project.include, [expected]);
    }
}
