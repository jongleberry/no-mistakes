use super::{manifest_path, report, ALL_FILES};
use crate::impacted_checks::render::render;
use no_mistakes_core::cli::Format;

fn saved(name: &str) -> String {
    std::fs::read_to_string(manifest_path(&format!("fixtures/impacted-checks/{name}"))).unwrap()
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
