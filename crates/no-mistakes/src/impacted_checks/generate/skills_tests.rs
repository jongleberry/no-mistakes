use super::super::{ImpactedChecksArgs, ImpactedChecksReport};
use super::{impacted_skills, SkillSignals, FRAMEWORK_SKILLS};
use crate::cli::Format;
use crate::codebase::ts_resolver::normalize_path;
use crate::impacted_checks::generate_impacted_checks;
use crate::impacted_checks::render::render;
use std::path::PathBuf;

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
        diagnose_empty: false,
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

fn saved(name: &str) -> String {
    std::fs::read_to_string(manifest_path(&format!("fixtures/impacted-checks/{name}"))).unwrap()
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
fn a_skill_leaves_every_existing_field_and_line_unchanged() {
    let with_skills = report(&ALL_FILES);
    assert!(!with_skills.skills.is_empty());
    let mut json: serde_json::Value =
        serde_json::from_str(&render(&with_skills, Format::Json).unwrap()).unwrap();
    assert!(json.as_object_mut().unwrap().remove("skills").is_some());
    let before: serde_json::Value = serde_json::from_str(&saved("skills-before-all.json")).unwrap();
    assert_eq!(json, before);

    let human = render(&with_skills, Format::Human).unwrap();
    let kept: String = human
        .lines()
        .filter(|line| !line.starts_with("Rules skill for these changes: "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(kept, saved("skills-before-all.human"));
    assert_eq!(human.lines().count() - kept.lines().count(), 5);
}

#[test]
fn a_change_without_a_signal_renders_exactly_as_before() {
    let none = report(&["docs/notes.md"]);
    assert_eq!(
        render(&none, Format::Json).unwrap(),
        saved("skills-before-none.json")
    );
    assert_eq!(
        render(&none, Format::Human).unwrap(),
        saved("skills-before-none.human")
    );
}

#[test]
fn paths_output_ignores_skills() {
    let with_skills = report(&ALL_FILES);
    let paths = render(&with_skills, Format::Paths).unwrap();
    assert!(!paths.contains("Rules skill"));
    assert!(paths.contains("vitest --project unit src/value.test.ts"));
}

#[test]
fn an_unmapped_framework_and_a_whole_project_check_add_nothing() {
    let report = report(&["docs/notes.md"]);
    let signals = SkillSignals {
        config: &Default::default(),
        changed_files: &report.changed_files,
        framework_files: &[(crate::tests::TestFramework::Go, vec!["a_test.go".into()])],
        generic_checks: &report.checks,
    };
    assert!(impacted_skills(&signals).is_empty());
}

#[test]
fn every_framework_skill_is_bundled() {
    let bundled = crate::skills::skill_names();
    for (_, skills) in FRAMEWORK_SKILLS {
        for skill in *skills {
            assert!(bundled.contains(skill), "`{skill}` is not a bundled skill");
        }
    }
}

fn rooted(files: &[&str]) -> Vec<(String, Vec<String>)> {
    report_in("skills-rooted", files)
        .skills
        .into_iter()
        .map(|skill| (skill.name, skill.files))
        .collect()
}

#[test]
fn a_queue_glob_that_already_carries_the_project_root_still_matches() {
    let file = "services/api/src/jobs/run.ts";
    assert_eq!(
        rooted(&[file]),
        vec![("queue-rules".to_string(), vec![file.to_string()])]
    );
}

#[test]
fn a_root_workflow_dir_matches_direct_yaml_children_only() {
    assert_eq!(
        rooted(&["ci.yml"]),
        vec![(
            "github-actions-rules".to_string(),
            vec!["ci.yml".to_string()]
        )]
    );
    assert!(rooted(&["sub/ci.yml"]).is_empty());
}

#[test]
fn an_action_dir_covers_everything_beneath_it() {
    let file = "local-actions/setup/action.yml";
    assert_eq!(
        rooted(&[file]),
        vec![("github-actions-rules".to_string(), vec![file.to_string()])]
    );
    assert!(rooted(&["services/api/README.md"]).is_empty());
}

#[test]
fn rule_named_checks_sharing_one_command_each_keep_their_skill() {
    let report = report_in("skills-shared-command", &["docs/both.txt"]);
    assert_eq!(
        report.checks.len(),
        1,
        "the two checks merge into one command"
    );
    let skills: Vec<_> = report.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(skills, ["dependency-rules", "postgresql-rules"]);
}
