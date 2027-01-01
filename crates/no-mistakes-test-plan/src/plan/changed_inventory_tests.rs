use super::*;

#[test]
fn append_unique_warnings_skips_duplicates_and_appends_new() {
    let existing = Warning {
        r#type: "project-include-empty".into(),
        message: "first project".into(),
        file: ".no-mistakes.yml".into(),
        line: None,
    };
    let same_type_other_project = Warning {
        r#type: "project-include-empty".into(),
        message: "second project".into(),
        file: ".no-mistakes.yml".into(),
        line: None,
    };
    let mut target = vec![existing.clone()];
    append_unique_warnings(&mut target, &[existing, same_type_other_project]);
    assert_eq!(target.len(), 2);
    assert_eq!(target[1].message, "second project");
}
