use super::is_static_requirement;

#[test]
fn versions_without_a_label_must_be_literals() {
    for argument in [
        r#".exact("1.0.0" + suffix)"#,
        r#".exact("1.0.\(patch)")"#,
        ".branch(branch)",
        r#".revision("a\(b)")"#,
        ".upToNextMajor(from: version)",
        r#""1.0.0"..<next"#,
        r#"first..."2.0.0""#,
        "requirement",
    ] {
        assert!(!is_static_requirement(argument), "{argument}");
    }
    for argument in [
        r#".exact("1.0.0")"#,
        ".exact(Version(1, 0, 0))",
        r#".branch("main")"#,
        r#".revision("abc123")"#,
        r#".upToNextMinor(from: "1.2.0")"#,
        r#""1.0.0"..<"2.0.0""#,
        r#""1.0.0"..."1.5.0""#,
        "// the \\(only) source\n .exact(\"1.0.0\")",
        "traits: [extra]",
    ] {
        assert!(is_static_requirement(argument), "{argument}");
    }
}
