use super::provenance::{classify, Verdict};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin};
use no_mistakes_rules_testing::test_no_live_repository_scan::config::DEFAULT_FIXTURE_DIRS;

pub(super) fn rule_fixture_root(rel: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rel)
        .join("fixture")
}
fn origin(anchor: PathAnchor, segments: &[&str]) -> PathOrigin {
    PathOrigin {
        anchor,
        dynamic: false,
        segments: segments.iter().map(|s| s.to_string()).collect(),
        ..PathOrigin::unknown()
    }
}
#[test]
fn glob_helpers_do_not_turn_a_filesystem_read_into_traversal() {
    use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
    use no_mistakes_core::codebase::dependencies::graph::{
        KnownCallTarget, ResolvedCallAlternatives, ResolvedCallCandidate, ResolvedCallSite,
        ResolvedCallTarget,
    };

    #[derive(serde::Deserialize)]
    struct Fixture {
        path: String,
        targets: Vec<(String, String)>,
    }
    let fixture: Fixture = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/test-no-live-repository-scan/unit-fixture/mixed-glob-targets.json"
    )))
    .unwrap();
    let targets = fixture
        .targets
        .into_iter()
        .map(|(specifier, export_path)| ResolvedCallCandidate {
            target: KnownCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                callable_id: None,
            },
            node: None,
        })
        .collect();
    let site = ResolvedCallSite {
        file: "scan.test.mjs".into(),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "inspect".into(),
        target: ResolvedCallTarget::Alternatives(
            ResolvedCallAlternatives::new(targets, false).into(),
        ),
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    };
    let segments = fixture.path.split('/').collect::<Vec<_>>();
    let mut path = origin(PathAnchor::Relative, &segments);
    path.unsafe_glob_segments = !PathOrigin::is_simple_glob(&fixture.path);
    path.unsafe_node_glob_segments = !PathOrigin::is_simple_node_glob(&fixture.path);

    assert!(super::enumerators::scan_of(&site, &[]).is_some());
    assert_eq!(
        super::provenance::classify_scan(
            Some(&path),
            &site,
            DEFAULT_FIXTURE_DIRS,
            std::path::Path::new("/")
        ),
        Verdict::Allowed
    );
}

#[test]
fn json_config_read_errors_poison_and_absolute_paths_stay_unpoisoned_when_missing() {
    use super::owned::env::{json_configs_poison, json_file_poisons};
    use no_mistakes_core::config::v2::schema::StringOrList;
    use no_mistakes_core::config::v2::NoMistakesConfig;

    let root = crate::registration::testing::live_scan::tests::rule_fixture_root(
        "test-no-live-repository-scan/facts",
    );
    assert!(json_file_poisons(&root.join("unreadable.json")));

    let absolute = std::env::current_dir()
        .unwrap()
        .join("no-such-nm-vitest.json");
    assert!(absolute.is_absolute());
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One(absolute.display().to_string()));
    assert!(!json_configs_poison(&root, &config));
}

#[test]
fn check_with_graph_skips_non_typescript_rule_applications() {
    use no_mistakes_core::codebase::dependencies::graph::{from_raw_maps, TsFactLookup};
    use no_mistakes_core::codebase::rules::rule_set::LiveScanGraphRequest;
    use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
    use no_mistakes_core::config::v2::schema::RuleDef;
    use no_mistakes_core::config::v2::NoMistakesConfig;

    struct EmptyFacts;
    impl TsFactLookup for EmptyFacts {
        fn get_ts_facts(&self, _: &std::path::Path) -> Option<&TsFileFacts> {
            None
        }
    }

    let root = std::path::PathBuf::from("/repo");
    let graph = from_raw_maps(root.clone(), Default::default(), Default::default());
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::RULE_ID.to_string(),
        enabled: true,
        options: serde_yaml::from_str("language: rust\n").unwrap(),
        ..Default::default()
    });
    let diagnostics = super::check_with_graph(LiveScanGraphRequest {
        root: &root,
        config: &config,
        graph: &graph,
        vitest: None,
        graph_files: &[],
        facts: &EmptyFacts,
        tsconfig_catalog: None,
        prepared_graph: None,
        session: None,
    })
    .unwrap();
    assert!(diagnostics.findings.is_empty());
    assert!(diagnostics.advisories.is_empty());
}

mod scan_origin;
