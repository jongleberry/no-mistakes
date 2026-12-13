use super::config::{Enumerator, Options, DEFAULT_FIXTURE_DIRS};
use super::enumerators::{enumerates, spied_enumerator};
use super::provenance::{classify, Verdict};
use crate::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin};

fn origin(anchor: PathAnchor, segments: &[&str]) -> PathOrigin {
    PathOrigin {
        anchor,
        segments: segments.iter().map(|s| s.to_string()).collect(),
        dynamic: false,
        env: None,
        env_diagnostic: None,
        captured_getter: None,
        getter: None,
        root_tails: Vec::new(),
        ambiguous_segments: false,
        unsafe_glob_segments: false,
        unsafe_node_glob_segments: false,
        inexact_components: false,
        known_join_suffix: 0,
        glob_cwd_len: None,
        parameter_parent: false,
        glob_array_pattern:
            crate::codebase::ts_source::module_facts::arguments::GlobArrayPattern::None,
        captured_env: None,
        param: None,
        param_member: None,
        param_owner: None,
        owner_line: None,
        reassigned_at: None,
        ..PathOrigin::unknown()
    }
}

#[test]
fn classify_separates_bounded_live_and_unresolved_roots() {
    let dirs = DEFAULT_FIXTURE_DIRS;
    assert_eq!(
        classify(None, dirs),
        Verdict::Unresolved(
            "the path argument was not recorded (spread argument or unparsed module)"
        )
    );
    let temp = origin(PathAnchor::Temp, &["x"]);
    assert_eq!(classify(Some(&temp), dirs), Verdict::Allowed);
    assert!(matches!(
        classify(Some(&origin(PathAnchor::SharedTemp, &[])), dirs),
        Verdict::Live(_)
    ));
    let fixture = origin(PathAnchor::Module, &["fixtures", "a"]);
    assert_eq!(classify(Some(&fixture), dirs), Verdict::Allowed);
    for anchor in [
        PathAnchor::Module,
        PathAnchor::Cwd,
        PathAnchor::Relative,
        PathAnchor::Absolute,
    ] {
        let live = origin(anchor, &["src"]);
        assert!(matches!(classify(Some(&live), dirs), Verdict::Live(_)));
    }
    let unknown = PathOrigin::unknown();
    assert!(matches!(
        classify(Some(&unknown), dirs),
        Verdict::Unresolved(_)
    ));
}

#[test]
fn enumerates_matches_builtins_and_configured_imports() {
    assert!(enumerates("node:fs", "readdirSync", &[]));
    assert!(enumerates("fs", "default.readdirSync", &[]));
    assert!(enumerates("fs", "promises.readdir", &[]));
    assert!(enumerates("fs/promises", "readdir", &[]));
    assert!(enumerates("fs-extra", "default.readdirSync", &[]));
    assert!(!enumerates("fs-extra", "copy", &[]));
    assert!(enumerates("fast-glob", "default", &[]));
    assert!(!enumerates("fs", "readFileSync", &[]));
    assert!(!enumerates("globby", "isDynamicPattern", &[]));
    let extra = [
        Enumerator {
            module: "node:fs".into(),
            export: Some("cpSync".into()),
        },
        Enumerator {
            module: "walker".into(),
            export: None,
        },
    ];
    assert!(enumerates("fs", "cpSync", &extra));
    assert!(enumerates("walker", "anything", &extra));
    assert!(!enumerates("fs", "writeFileSync", &extra));
    // A mocked method counts when it is built in or a configured export name.
    assert!(spied_enumerator("readdirSync", &[]));
    assert!(spied_enumerator("globSync", &[]));
    assert!(spied_enumerator("cpSync", &extra));
    assert!(!spied_enumerator("existsSync", &extra));
}

#[test]
fn glob_helpers_do_not_turn_a_filesystem_read_into_traversal() {
    use crate::codebase::dependencies::extract::InvocationKind;
    use crate::codebase::dependencies::graph::{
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
fn options_validate_and_default_fixture_dirs() {
    let valid: Options = serde_yaml::from_str("fixtureDirs: [golden]").unwrap();
    valid.validate().unwrap();
    assert_eq!(valid.fixture_dirs(), ["golden"]);
    assert_eq!(Options::default().fixture_dirs(), DEFAULT_FIXTURE_DIRS);
    for bad in [
        "fixtureDirs: []",
        "fixtureDirs: ['a/b']",
        "enumerators: [{module: ' '}]",
        "enumerators: [{module: fs, export: ''}]",
        "runtimeAssets: [{root: '', reason: why}]",
        "runtimeAssets: [{root: ./, reason: why}]",
        "runtimeAssets: [{root: /abs, reason: why}]",
        "runtimeAssets: [{root: 'a\\\\b', reason: why}]",
        "runtimeAssets: [{root: a/../b, reason: why}]",
        "runtimeAssets: [{root: a, reason: ' '}]",
        "analyzers: [{command: ''}]",
        "analyzers: [{command: a/b}]",
        "analyzers: [{command: widget-audit, args: ['']}]",
    ] {
        let options: Options = serde_yaml::from_str(bad).unwrap();
        assert!(options.validate().is_err(), "{bad}");
    }
    assert!(serde_yaml::from_str::<Options>("unknown: true").is_err());
}

#[test]
fn runtime_assets_match_whole_segments_of_literal_paths_only() {
    use super::assets::{contains, scan_base};
    use std::path::Path;
    let root = Path::new("/repo");
    let file = Path::new("/repo/src/status.ts");
    let declared = |origin: &PathOrigin, root: &Path, file: &Path| {
        scan_base(origin, root, file, false, false)
            .is_some_and(|base| contains("./db/migrations/", &base))
    };
    let at = |anchor, segments: &[&str]| declared(&origin(anchor, segments), root, file);
    assert!(at(PathAnchor::Module, &["..", "db", "migrations"]));
    assert!(at(PathAnchor::Module, &["..", "db", "migrations", "sub"]));
    assert!(!at(PathAnchor::Cwd, &["db", "migrations"]));
    assert!(!at(PathAnchor::Relative, &["db", "migrations"]));
    // Near misses, the parent, and a climb out of the repository are not assets.
    assert!(!at(PathAnchor::Module, &["..", "db", "migrations-src"]));
    assert!(!at(PathAnchor::Module, &["..", "db"]));
    assert!(!at(
        PathAnchor::Module,
        &["..", "..", "..", "db", "migrations"]
    ));
    assert!(at(PathAnchor::Absolute, &["repo", "db", "migrations"]));
    assert!(at(
        PathAnchor::Absolute,
        &["repo", "db", "migrations", "sub"]
    ));
    assert!(!at(PathAnchor::Absolute, &["repo", "db", "migrations-src"]));
    assert!(!at(
        PathAnchor::Absolute,
        &["elsewhere", "db", "migrations"]
    ));
    assert!(!at(PathAnchor::Absolute, &["db", "migrations"]));
    assert!(!at(PathAnchor::Temp, &["db", "migrations"]));
    assert!(declared(
        &origin(PathAnchor::Absolute, &["C:", "repo", "db", "migrations"]),
        Path::new(r"C:\repo"),
        file,
    ));
    let mut dynamic = origin(PathAnchor::Absolute, &["repo", "db", "migrations"]);
    dynamic.dynamic = true;
    assert!(!declared(&dynamic, root, file));
    let mut env = origin(PathAnchor::Absolute, &["repo", "db", "migrations"]);
    env.env = Some("X".into());
    assert!(!declared(&env, root, file));
    let mut native_separator = origin(PathAnchor::Absolute, &["repo", "db", "migrations"]);
    native_separator.ambiguous_segments = true;
    assert_eq!(
        declared(&native_separator, root, file),
        no_mistakes_invocation::platform::path::is_windows_host()
    );
    // A file outside the invocation root cannot anchor a module-relative path.
    let outside = Path::new("/elsewhere/status.ts");
    assert!(!declared(
        &origin(PathAnchor::Module, &["db", "migrations"]),
        root,
        outside,
    ));
}

#[test]
fn only_unconditional_owned_writes_that_precede_the_call_dominate_it() {
    use super::owned::env::{dominated, owned_origin};
    use crate::codebase::ts_source::module_facts::arguments::{
        ConditionalPlace, EnvWrite, PathProvenance, WriteScope,
    };
    let write = |name: &str, anchor, scope, end| EnvWrite {
        line: 1,
        cleared: false,
        name: name.into(),
        end,
        origin: origin(anchor, &[]),
        scope,
    };
    let provenance = PathProvenance {
        env_writes: vec![
            write("TOP", PathAnchor::Temp, WriteScope::Program, 10),
            write("LIVE", PathAnchor::Relative, WriteScope::Program, 10),
            write("BODY", PathAnchor::Temp, WriteScope::Function(20, 60), 30),
            write("HOOK", PathAnchor::Temp, WriteScope::Hook(0, 200), 50),
            write(
                "COND",
                PathAnchor::Temp,
                WriteScope::Conditional(ConditionalPlace::unmarked()),
                10,
            ),
        ],
        test_callbacks: vec![(100, 150)],
        ..PathProvenance::default()
    };
    let fixture_dirs = vec!["golden".to_owned()];
    assert!(dominated(&provenance, "TOP", 10, &fixture_dirs));
    assert!(!dominated(&provenance, "TOP", 9, &fixture_dirs));
    assert!(!dominated(&provenance, "LIVE", 90, &fixture_dirs));
    assert!(!dominated(&provenance, "COND", 90, &fixture_dirs));
    assert!(!dominated(&provenance, "OTHER", 90, &fixture_dirs));
    assert!(dominated(&provenance, "BODY", 40, &fixture_dirs));
    assert!(!dominated(&provenance, "BODY", 25, &fixture_dirs));
    assert!(!dominated(&provenance, "BODY", 70, &fixture_dirs));
    // A hook covers test callbacks in its scope, not the registering scope itself.
    assert!(dominated(&provenance, "HOOK", 120, &fixture_dirs));
    assert!(!dominated(&provenance, "HOOK", 160, &fixture_dirs));
    assert!(!dominated(&provenance, "HOOK", 70, &fixture_dirs));
    let mut climb = write("CLIMB", PathAnchor::Temp, WriteScope::Program, 10);
    climb.origin = origin(PathAnchor::Temp, &[".."]);
    let mut climbed = provenance.clone();
    climbed.env_writes.push(climb);
    assert!(!dominated(&climbed, "CLIMB", 90, &fixture_dirs));
    let fixture = EnvWrite {
        line: 1,
        cleared: false,
        name: "GOLDEN".into(),
        end: 10,
        origin: origin(PathAnchor::Module, &["golden", "data"]),
        scope: WriteScope::Program,
    };
    let mut with_fixture = provenance;
    with_fixture.env_writes.push(fixture);
    assert!(dominated(&with_fixture, "GOLDEN", 10, &fixture_dirs));
    assert!(!dominated(&with_fixture, "GOLDEN", 10, &[]));
    assert!(owned_origin(
        &origin(PathAnchor::Module, &["..", "golden"]),
        &fixture_dirs
    ));
    assert!(!owned_origin(
        &origin(PathAnchor::Temp, &["..", "golden"]),
        &fixture_dirs
    ));
}

#[test]
fn json_workspace_unstub_envs_poisons_when_the_key_cannot_be_ruled_out() {
    use super::owned::env::json_text_poisons;
    assert!(!json_text_poisons(
        r#"[{ "test": { "include": ["tests/**/*.test.ts"] } }]"#
    ));
    assert!(json_text_poisons(
        r#"[{ "test": { "include": ["tests/**/*.test.ts"], "unstubEnvs": false } }]"#
    ));
    assert!(json_text_poisons(
        "// restored between cases\n[{ \"test\": { \"unstubEnvs\": true } }]"
    ));
    assert!(json_text_poisons("{"));
    assert!(!json_text_poisons(""));
}

#[test]
fn json_config_read_errors_poison_and_absolute_paths_stay_unpoisoned_when_missing() {
    use super::owned::env::{json_configs_poison, json_file_poisons};
    use crate::config::v2::schema::StringOrList;
    use crate::config::v2::NoMistakesConfig;

    let root = crate::test_support::rule_fixture_root("test-no-live-repository-scan/facts");
    assert!(json_file_poisons(&root.join("unreadable.json")));

    let absolute = std::env::current_dir()
        .unwrap()
        .join("no-such-nm-vitest.json");
    assert!(absolute.is_absolute());
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One(absolute.display().to_string()));
    assert!(!json_configs_poison(&root, &config));
}

mod scan_origin;
