use super::super::config::{Enumerator, DEFAULT_FIXTURE_DIRS};
use super::super::enumerators::{enumerates, spied_enumerator};
use super::{classify, Verdict};
use no_mistakes_ts_facts::module_facts::arguments::{PathAnchor, PathOrigin};

pub(in super::super) fn origin(anchor: PathAnchor, segments: &[&str]) -> PathOrigin {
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
        glob_array_pattern: no_mistakes_ts_facts::module_facts::arguments::GlobArrayPattern::None,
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
