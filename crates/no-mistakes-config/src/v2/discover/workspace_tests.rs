use super::{go_work_file, go_work_modules};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;

#[test]
fn parses_use_and_local_replaces() {
    let text = "\
go 1.22

use (
\t.
\t./sdk
)

replace example.com/single => ./single
replace example.com/remote => example.com/other v1.2.3

replace (
\texample.com/quoted v1.0.0 => \"\\x2e/quoted\"
\texample.com/spaced => \"./dir with spaces\"
\texample.com/abs => /opt/mod
\texample.com/ver v1.0.0 => example.com/fork v1.0.1
)
";
    let parsed = go_work_file(text).unwrap();
    let mut expected_uses = BTreeSet::new();
    expected_uses.insert(RepoPath::parse(".").unwrap());
    expected_uses.insert(RepoPath::parse("sdk").unwrap());
    assert_eq!(parsed.uses, expected_uses);
    assert_eq!(go_work_modules(text).unwrap(), expected_uses);
    assert!(!parsed.has_unreadable_replace);

    let mut replaces = parsed.local_replaces;
    replaces.sort();
    assert_eq!(
        replaces,
        vec!["./dir with spaces", "./quoted", "./single", "/opt/mod"]
    );
}

#[test]
fn undecodable_replace_escape_keeps_uses_and_marks_unreadable() {
    let text = "\
go 1.22
use ./sdk
replace example.com/bad => \"./\\xff/bad\"
replace example.com/good => ./good
";
    let parsed = go_work_file(text).unwrap();
    assert_eq!(parsed.uses.len(), 1);
    assert_eq!(parsed.local_replaces, vec!["./good"]);
    assert!(parsed.has_unreadable_replace);
}

#[test]
fn invalid_go_work_returns_err() {
    assert!(go_work_file("use (\n\t./sdk\n").is_err());
}
