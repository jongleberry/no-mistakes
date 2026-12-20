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
