use super::validate_supersedes;
use crate::config::v2::schema::{CheckCommandDef, CheckFileArgs};

fn check(name: &str, covers: &[&str]) -> CheckCommandDef {
    CheckCommandDef {
        name: name.into(),
        supersedes: covers.iter().map(|name| (*name).into()).collect(),
        file_args: CheckFileArgs::None,
        ..Default::default()
    }
}

#[test]
fn supersedes_allows_independent_whole_project_checks() {
    assert!(validate_supersedes(&[check("broad", &["small"]), check("small", &[])]).is_ok());
}

#[test]
fn supersedes_rejects_missing_ambiguous_or_chained_targets() {
    for invalid in [
        vec![check("broad", &["missing"])],
        vec![check("broad", &["broad"])],
        vec![
            check("broad", &["small"]),
            check("small", &[]),
            check("small", &[]),
        ],
        vec![
            check("broad", &["small"]),
            check("small", &["tiny"]),
            check("tiny", &[]),
        ],
        vec![
            check("broad", &["small"]),
            check("broad", &[]),
            check("small", &[]),
        ],
        vec![check("", &["small"]), check("small", &[])],
        vec![check("broad", &[""]), check("", &[])],
    ] {
        assert!(validate_supersedes(&invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn duplicate_supersession_names_both_entries_and_the_fix() {
    let error = validate_supersedes(&[
        check("broad", &["small"]),
        check("other", &["small"]),
        check("small", &[]),
    ])
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "checks.commands[0].supersedes and checks.commands[1].supersedes both reference small; remove one reference"
    );
}

#[test]
fn supersedes_rejects_file_arguments_at_either_end() {
    for index in 0..2 {
        let mut invalid = [check("broad", &["small"]), check("small", &[])];
        invalid[index].file_args = CheckFileArgs::Append;
        assert!(validate_supersedes(&invalid).is_err(), "{invalid:?}");
    }
}
