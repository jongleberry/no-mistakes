use super::{collect, is_native_retry_source};
use std::path::Path;

#[test]
fn nextest_profiles_overrides_table_retries_and_errors() {
    assert!(is_native_retry_source(Path::new(".config/nextest.toml")));
    assert!(is_native_retry_source(Path::new("custom.nextest.toml")));
    assert!(!is_native_retry_source(Path::new("Cargo.toml")));

    let toml = r#"
[profile.ci]
retries = { backoff = "exponential", count = 3 }

[[profile.ci.overrides]]
filter = "test(flaky)"
retries = 2
"#;
    let found = collect(Path::new("nextest.toml"), toml).expect("valid nextest.toml");
    assert_eq!(found.len(), 2);

    assert!(collect(Path::new("nextest.toml"), "[profile.ci").is_err());
    assert!(collect(Path::new("nextest.toml"), "[default]\nfoo = 1")
        .unwrap()
        .is_empty());
    assert!(collect(Path::new("notes.txt"), "").unwrap().is_empty());
}

#[test]
fn nunit_retry_with_and_without_count_and_invalid_csharp() {
    let cs = r#"
using NUnit.Framework;
class T {
    [Retry(2)]
    public void A() {}
    [Retry]
    public void B() {}
    [Retry(count)]
    public void C() {}
}
"#;
    let found = collect(Path::new("T.cs"), cs).expect("valid C#");
    assert_eq!(found.len(), 3);
    assert!(collect(Path::new("Bad.cs"), "class T { [Retry( {").is_err());
}

#[test]
fn sibling_namespace_aliases_are_scoped_across_all_csharp_test_rules() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/csharp-sibling-namespace-aliases/SiblingAliases.cs");
    let source = std::fs::read_to_string(&path).expect("saved sibling namespace fixture");

    let bodies = crate::test_no_duplicate_bodies::native::collect(&path, &source)
        .expect("duplicate-body collection");
    assert_eq!(
        bodies.len(),
        4,
        "only Alpha's four [Attr] methods are tests; Beta's [Attr] is not a test attribute"
    );
    assert!(bodies.iter().all(|b| b.line < 38));

    let skips = crate::test_no_skips::scan_source(
        "SiblingAliases.cs",
        &path,
        &source,
        &crate::test_no_skips::Options::default(),
    )
    .expect("test-no-skips scan");
    assert_eq!(
        skips.len(),
        1,
        "only Alpha's [SkipAttr] should be reported, not Beta's custom alias"
    );
    assert!(skips[0].line < 38);

    let retries = collect(&path, &source).expect("test-reliability collection");
    assert_eq!(
        retries.len(),
        1,
        "only Alpha's [RetryAttr(3)] should be reported, not Beta's custom alias"
    );
    assert!(retries[0].line < 38);
}
