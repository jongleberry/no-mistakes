use super::super::{parse_checked, parse_local_replaces_checked};
use super::{parse_replacement, GoModLocalReplaces, ParsedReplacement};

#[test]
fn parses_single_and_block_local_replaces() {
    assert_eq!(
        parse_replacement("example.com/sdk => ./sdk").unwrap(),
        ParsedReplacement::Local("./sdk".to_string())
    );
    assert_eq!(
        parse_replacement("example.com/remote => example.com/other v1.2.3").unwrap(),
        ParsedReplacement::Remote
    );

    let content = "\
module example.com/root

go 1.22

replace example.com/sdk => ./sdk // local sdk
replace example.com/quoted v1.0.0 => \"./dir with spaces/pkg\"
replace example.com/raw => `./raw//pkg`
replace example.com/remote => example.com/other v1.2.3

replace (
\texample.com/nested => ./nested/mod
\texample.com/parent v0.1.0 => ../shared
\texample.com/self => .
\texample.com/abs => /opt/local/mod
\texample.com/ver v1.0.0 => example.com/fork v1.0.1
)
";
    assert_eq!(
        parse_local_replaces_checked(content).unwrap(),
        GoModLocalReplaces {
            targets: vec![
                "./sdk".into(),
                "./dir with spaces/pkg".into(),
                "./raw//pkg".into(),
                "./nested/mod".into(),
                "../shared".into(),
                ".".into(),
                "/opt/local/mod".into(),
            ],
            has_unreadable_replace: false,
        }
    );
}

#[test]
fn decodes_go_string_escapes_in_replace_targets() {
    for raw in [
        r#""\x2e/sdk""#,
        r#""\056/sdk""#,
        r#""\u002e/sdk""#,
        r#""\U0000002e/sdk""#,
    ] {
        let line = format!("example.com/sdk => {raw}");
        assert_eq!(
            parse_replacement(&line).unwrap(),
            ParsedReplacement::Local("./sdk".to_string()),
            "{raw}"
        );
    }

    let content = "\
module example.com/root
go 1.22
replace (
\texample.com/hex => \"\\x2e/sdk\"
\texample.com/oct => \"\\056/oct\"
)
";
    assert_eq!(
        parse_local_replaces_checked(content).unwrap(),
        GoModLocalReplaces {
            targets: vec!["./sdk".into(), "./oct".into()],
            has_unreadable_replace: false,
        }
    );
}

#[test]
fn undecodable_replace_escape_does_not_reject_go_mod() {
    assert_eq!(
        parse_replacement(r#"example.com/bad => "\xff/sdk""#).unwrap(),
        ParsedReplacement::UnreadableLocal
    );
    let content = "\
module example.com/root
go 1.22
require example.com/dep v1.0.0
replace example.com/bad => \"\\xff/sdk\"
replace example.com/sdk => ./sdk
";
    let packages = parse_checked(content).unwrap();
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].name, "example.com/dep");
    assert_eq!(
        parse_local_replaces_checked(content).unwrap(),
        GoModLocalReplaces {
            targets: vec!["./sdk".into()],
            has_unreadable_replace: true,
        }
    );
}

#[test]
fn rejects_invalid_replace_syntax() {
    for bad in [
        "example.com/a =>",
        "example.com/a => ./b => ./c",
        "example.com/a => \"unterminated",
    ] {
        assert!(parse_replacement(bad).is_err(), "{bad:?}");
    }
    assert!(parse_local_replaces_checked(
        "module example.com/root\nreplace (\n\texample.com/a v1.0.0\n)\n"
    )
    .is_err());
}

#[test]
fn empty_and_remote_only_replaces_return_empty() {
    let content = "\
module example.com/root
go 1.22
replace ()
replace example.com/a => example.com/b v1.0.0
";
    assert_eq!(
        parse_local_replaces_checked(content).unwrap(),
        GoModLocalReplaces::default()
    );
}
