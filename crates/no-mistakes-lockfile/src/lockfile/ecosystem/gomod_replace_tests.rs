use super::super::parse_local_replaces_checked;

#[test]
fn parses_single_and_block_local_replaces() {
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
        vec![
            "./sdk",
            "./dir with spaces/pkg",
            "./raw//pkg",
            "./nested/mod",
            "../shared",
            ".",
            "/opt/local/mod",
        ]
    );
}

#[test]
fn rejects_invalid_replace_syntax() {
    for bad in [
        "module example.com/root\nreplace example.com/a =>\n",
        "module example.com/root\nreplace example.com/a => ./b => ./c\n",
        "module example.com/root\nreplace example.com/a => \"unterminated\n",
        "module example.com/root\nreplace (\n\texample.com/a v1.0.0\n)\n",
    ] {
        assert!(parse_local_replaces_checked(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn empty_and_remote_only_replaces_return_empty() {
    let content = "\
module example.com/root
go 1.22
replace ()
replace example.com/a => example.com/b v1.0.0
";
    assert!(parse_local_replaces_checked(content).unwrap().is_empty());
}
