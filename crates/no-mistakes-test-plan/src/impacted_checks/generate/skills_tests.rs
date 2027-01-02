use super::super::{ImpactedChecksArgs, ImpactedChecksReport};
use super::{impacted_skills, SkillSignals, FRAMEWORK_SKILLS};
use crate::impacted_checks::generate_impacted_checks;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use std::path::PathBuf;

#[path = "skills_tests/rendering.rs"]
mod rendering;
#[path = "skills_tests/scope.rs"]
mod scope;

const ALL_FILES: [&str; 8] = [
    "src/value.ts",
    ".github/workflows/ci.yml",
    ".github/actions/setup/action.yml",
    "package.json",
    "pnpm-lock.yaml",
    "services/api/db/001.sql",
    "services/api/producers/send.ts",
    "docs/notes.md",
];

fn manifest_path(relative: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../")
            .join(relative),
    )
}

fn report(files: &[&str]) -> ImpactedChecksReport {
    report_in("skills", files)
}

fn report_in(fixture: &str, files: &[&str]) -> ImpactedChecksReport {
    let args = ImpactedChecksArgs {
        files: files.iter().map(PathBuf::from).collect(),
        root: manifest_path(&format!("test-cases/impacted-checks/{fixture}")),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        changed_file: Vec::new(),
        changed_files: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        diff_content: None,
        format: None,
        json: false,
        environment: "pre-push".to_string(),
        generic_only: false,
        skip_always: false,
        timings: false,
        full_warning_files: false,
        diagnose_empty: false,
        configuration: None,
    };
    generate_impacted_checks(&args).unwrap()
}

fn skills(files: &[&str]) -> Vec<(String, Vec<String>)> {
    report(files)
        .skills
        .into_iter()
        .map(|skill| (skill.name, skill.files))
        .collect()
}

fn expect(files: &[&str], skill: &str, covered: &[&str]) {
    let found = skills(files);
    let covered: Vec<String> = covered.iter().map(|file| file.to_string()).collect();
    assert_eq!(found, vec![(skill.to_string(), covered)], "{files:?}");
}

#[test]
fn each_signal_names_its_skill_and_the_files_that_triggered_it() {
    expect(&["src/value.ts"], "testing-rules", &["src/value.test.ts"]);
    expect(
        &[".github/workflows/ci.yml"],
        "github-actions-rules",
        &[".github/workflows/ci.yml"],
    );
    expect(
        &[".github/actions/setup/action.yml"],
        "github-actions-rules",
        &[".github/actions/setup/action.yml"],
    );
    expect(&["package.json"], "dependency-rules", &["package.json"]);
    expect(
        &["services/api/db/001.sql"],
        "postgresql-rules",
        &["services/api/db/001.sql"],
    );
    expect(
        &["services/api/producers/send.ts"],
        "queue-rules",
        &["services/api/producers/send.ts"],
    );
}

#[test]
fn a_check_named_after_a_rule_points_at_that_rules_skill() {
    // `notes.lock` is no lockfile the planner knows; only the check's name maps it.
    expect(
        &["docs/notes.lock"],
        "dependency-rules",
        &["docs/notes.lock"],
    );
}

#[test]
fn files_without_a_signal_name_no_skill() {
    assert!(skills(&["docs/notes.md"]).is_empty());
    assert!(skills(&["services/api/db/readme.md"]).is_empty());
    assert!(skills(&[]).is_empty());
}

#[test]
fn all_signals_are_sorted_by_skill_name() {
    let names: Vec<String> = skills(&ALL_FILES)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        names,
        [
            "dependency-rules",
            "github-actions-rules",
            "postgresql-rules",
            "queue-rules",
            "testing-rules"
        ]
    );
}

#[test]
fn an_unmapped_framework_and_a_whole_project_check_add_nothing() {
    let report = report(&["docs/notes.md"]);
    let signals = SkillSignals {
        config: &Default::default(),
        changed_files: &report.changed_files,
        framework_files: &[(
            no_mistakes_core::tests::TestFramework::Go,
            vec!["a_test.go".into()],
        )],
        generic_checks: &report.checks,
    };
    assert!(impacted_skills(&signals).is_empty());
}

#[test]
fn native_lockfiles_name_dependency_rules_without_generic_checks() {
    for lock in [
        "uv.lock",
        "poetry.lock",
        "composer.lock",
        "services/php/composer.lock",
    ] {
        let signals = SkillSignals {
            config: &Default::default(),
            changed_files: &[lock.to_string()],
            framework_files: &[],
            generic_checks: &[],
        };
        let found: Vec<_> = impacted_skills(&signals)
            .into_iter()
            .map(|skill| (skill.name, skill.files))
            .collect();
        assert_eq!(
            found,
            vec![("dependency-rules".to_string(), vec![lock.to_string()])],
            "{lock}"
        );
    }
    let unknown = SkillSignals {
        config: &Default::default(),
        changed_files: &["docs/notes.lock".to_string()],
        framework_files: &[],
        generic_checks: &[],
    };
    assert!(impacted_skills(&unknown).is_empty());
}

#[test]
fn every_framework_skill_is_bundled() {
    let bundled = no_mistakes_core::skills::skill_names();
    for (_, skills) in FRAMEWORK_SKILLS {
        for skill in *skills {
            assert!(bundled.contains(skill), "`{skill}` is not a bundled skill");
        }
    }
}
