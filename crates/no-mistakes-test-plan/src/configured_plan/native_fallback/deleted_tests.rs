use super::*;
use no_mistakes_core::codebase::test_discovery::TestExecutionTarget;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::tests::plan_config::UNTRACED_DELETED_FILE_WARNING;
use no_mistakes_core::tests::{Confidence, ImpactReason};

const ROOT: &str = "/repo";
const HELPER: &str = "bakery/tests/Support/LoafFactory.php";
const TEST: &str = "bakery/tests/Unit/LoafTest.php";

fn run(
    framework: TestFramework,
    config: &NoMistakesConfig,
    all_tests: &[PathBuf],
    discovered: &DiscoveredTests,
    changed: &[PathBuf],
    deleted: &[PathBuf],
    selected: &BTreeMap<PathBuf, SelectedTest>,
) -> NativeFallbackResult {
    let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&[])));
    let scope = NativeFallbackScope {
        framework,
        root: Path::new(ROOT),
        config,
        all_tests,
        discovered,
        dotnet_facts: None,
        allow_full_suite_fallback: false,
        unknown_users: None,
        graph: None,
        sources: &sources,
        go_module_boundaries: None,
        revisions: None,
        diff_files: &[],
        links: None,
    };
    native_fallback_selection(NativeFallbackSelectionInputs {
        warning_files: Default::default(),
        scope,
        changed_files: changed,
        deleted_files: deleted,
        selected_map: selected,
        extra_traced_changed_files: &HashSet::new(),
        owners: &mut Default::default(),
        used: &HashSet::new(),
    })
}

fn php_run(
    apps: &[&str],
    all: &[PathBuf],
    changed: &[PathBuf],
    deleted: &[PathBuf],
    selected: &BTreeMap<PathBuf, SelectedTest>,
) -> NativeFallbackResult {
    let test = Path::new(ROOT).join(TEST);
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = apps.iter().map(|app| (*app).to_string()).collect();
    let target = TestExecutionTarget {
        cwd: None,
        runner: "php".into(),
        config: Some("bakery".into()),
        workspace: false,
        project: None,
        base_command: vec!["phpunit".into()],
        runner_args: vec![TEST.into()],
    };
    let mut disc = DiscoveredTests::default();
    disc.tests = vec![test.clone()];
    disc.targets_by_path = BTreeMap::from([(test, vec![target])]);
    run(
        TestFramework::Php,
        &config,
        all,
        &disc,
        changed,
        deleted,
        selected,
    )
}

fn assert_untraced(result: &NativeFallbackResult, file: &str) {
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].r#type, "untraced-deleted-file");
    assert_eq!(result.warnings[0].file, file);
}

#[test]
fn deleted_helper_warns_and_triggers_package_fallback() {
    let test = Path::new(ROOT).join(TEST);
    let del = [Path::new(ROOT).join(HELPER)];
    let res = php_run(&["bakery"], &[test], &[], &del, &BTreeMap::new());
    assert_eq!(res.fallback.as_ref().unwrap().1.len(), 1);
    assert_untraced(&res, HELPER);
}

#[test]
fn deleted_helper_warns_when_all_tests_is_empty() {
    let mut config = NoMistakesConfig::default();
    config.tests.dart.packages = vec!["empty".into()];
    let del = [Path::new(ROOT).join("empty/test/support/empty_factory.dart")];
    let disc = DiscoveredTests::default();
    let res = run(
        TestFramework::Dart,
        &config,
        &[],
        &disc,
        &[],
        &del,
        &BTreeMap::new(),
    );
    assert!(res.fallback.is_none());
    assert_untraced(&res, "empty/test/support/empty_factory.dart");
}

#[test]
fn deleted_helper_warns_when_owning_package_has_no_tests() {
    let test = Path::new(ROOT).join(TEST);
    let del = [Path::new(ROOT).join("empty/tests/Support/EmptyFactory.php")];
    let res = php_run(&["bakery", "empty"], &[test], &[], &del, &BTreeMap::new());
    assert!(res.fallback.is_none());
    assert_untraced(&res, "empty/tests/Support/EmptyFactory.php");
}

#[test]
fn deleted_test_file_emits_no_fallback_or_warning() {
    let test = Path::new(ROOT).join(TEST);
    let del = [Path::new(ROOT).join("bakery/tests/Unit/GoneTest.php")];
    let res = php_run(&["bakery"], &[test], &[], &del, &BTreeMap::new());
    assert!(res.fallback.is_none() && res.warnings.is_empty());
}

#[test]
fn only_untraced_deleted_file_warning_belongs_on_stderr() {
    let warn = |r#type: &str, message: &str, file: &str| Warning {
        r#type: r#type.into(),
        message: message.into(),
        file: file.into(),
        line: None,
    };
    let msg = "File `src/helper.rs` was deleted; cargo users of it could not be determined.";
    assert!(warn(UNTRACED_DELETED_FILE_WARNING, msg, "src/helper.rs").belongs_on_stderr());
    assert!(!warn(
        "deleted-file",
        "File `src/helper.ts` was deleted.",
        "src/helper.ts"
    )
    .belongs_on_stderr());
}

#[test]
fn edited_php_helper_self_reason_still_triggers_package_fallback() {
    let (helper, test) = (Path::new(ROOT).join(HELPER), Path::new(ROOT).join(TEST));
    let all = [helper.clone(), test.clone()];
    let sel = |path: &Path, changed: &str, via: &str| {
        let reason = ImpactReason::new(
            changed.into(),
            vec![changed.into()],
            vec![via.into()],
            vec![],
        );
        let item = SelectedTest {
            test_file: relative_path(Path::new(ROOT), path),
            kind: None,
            native_scope: Default::default(),
            confidence: Confidence::High,
            reasons: vec![reason],
            targets: vec![],
        };
        BTreeMap::from([(path.to_path_buf(), item)])
    };
    let helper_self = php_run(
        &["bakery"],
        &all,
        std::slice::from_ref(&helper),
        &[],
        &sel(&helper, HELPER, "self"),
    );
    assert!(helper_self.fallback.is_some() && helper_self.warnings.is_empty());
    let test_self = php_run(
        &["bakery"],
        &all,
        std::slice::from_ref(&test),
        &[],
        &sel(&test, TEST, "self"),
    );
    assert!(test_self.fallback.is_none());
    let helper_dep = php_run(
        &["bakery"],
        &all,
        &[helper],
        &[],
        &sel(&test, HELPER, "dependency"),
    );
    assert!(helper_dep.fallback.is_none());
}
