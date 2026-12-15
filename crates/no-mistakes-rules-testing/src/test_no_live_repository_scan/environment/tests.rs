use super::super::provenance::tests::origin;
use no_mistakes_ts_facts::module_facts::arguments::{PathAnchor, PathOrigin};
#[test]
fn runtime_assets_match_whole_segments_of_literal_paths_only() {
    use super::super::assets::{contains, scan_base};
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
    use super::{lifecycle::dominated, owned_origin};
    use no_mistakes_ts_facts::module_facts::arguments::{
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
    use super::json_text_poisons;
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
