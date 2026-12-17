use super::{check_source, compile_allow, AllowEntry, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;

fn scan_source(source: &str, yaml: &str) -> Vec<RuleFinding> {
    let opts: Options = serde_yaml::from_str(yaml).unwrap();
    check_source(
        ".github/workflows/ci.test.mts",
        source,
        &compile_allow(&opts.allow),
    )
}

#[test]
fn property_to_be_is_a_finding() {
    let findings = scan_source("expect(step?.['timeout-minutes']).toBe(10)\n", "{}");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]
        .message
        .contains("duplicates a timeout-minutes value"));
}

#[test]
fn unquoted_bracket_property_to_be_is_a_finding() {
    assert_eq!(
        scan_source("expect(job['timeout-minutes']).toBe(10)\n", "{}").len(),
        1
    );
}

#[test]
fn double_quoted_bracket_property_to_be_is_a_finding() {
    assert_eq!(
        scan_source(r#"expect(job["timeout-minutes"]).toBe(10)"#, "{}").len(),
        1
    );
}

#[test]
fn property_to_equal_is_a_finding() {
    let findings = scan_source("expect(job.timeoutMinutes).toEqual(8)\n", "{}");
    assert_eq!(findings.len(), 1, "{findings:?}");
}

#[test]
fn property_to_strict_equal_is_a_finding() {
    assert_eq!(
        scan_source("expect(job.timeoutMinutes).toStrictEqual(10)\n", "{}").len(),
        1
    );
}

#[test]
fn to_contain_with_digit_is_a_finding() {
    let findings = scan_source(
        r#"expect(job?.['timeout-minutes']).toContain("&& '45'")"#,
        "{}",
    );
    assert_eq!(findings.len(), 1, "{findings:?}");
}

#[test]
fn range_assertion_passes() {
    assert!(scan_source(
        "expect(step?.['timeout-minutes']).toBeLessThanOrEqual(job?.['timeout-minutes'])\n",
        "{}"
    )
    .is_empty());
}

#[test]
fn to_contain_without_digit_passes() {
    assert!(scan_source(
        "expect(job?.['timeout-minutes']).toContain('HOST_SUPERVISION_READY')\n",
        "{}"
    )
    .is_empty());
}

#[test]
fn yaml_without_digits_is_silent() {
    assert!(scan_source("timeout-minutes: fromJSON(vars.BUDGET)\n", "{}").is_empty());
}

#[test]
fn quoted_yaml_numeric_string_is_a_finding() {
    assert_eq!(scan_source("timeout-minutes: '15'\n", "{}").len(), 1);
    assert_eq!(scan_source("timeout-minutes: \"15\"\n", "{}").len(), 1);
}

#[test]
fn longer_yaml_key_is_silent() {
    assert!(scan_source("default-timeout-minutes: 15\n", "{}").is_empty());
}

#[test]
fn equality_without_literal_is_silent() {
    assert!(scan_source("expect(job.timeoutMinutes).toBe(expectedTimeout)\n", "{}").is_empty());
}

#[test]
fn full_line_comment_is_silent() {
    assert!(scan_source("// expect(job.timeoutMinutes).toBe(10)\n", "{}").is_empty());
    assert!(scan_source("// previous value: timeout-minutes: 15\n", "{}").is_empty());
}

#[test]
fn quoted_yaml_keys_are_findings() {
    assert_eq!(scan_source("'timeout-minutes': 15\n", "{}").len(), 1);
    assert_eq!(scan_source("\"timeout-minutes\": 15\n", "{}").len(), 1);
}

#[test]
fn same_line_independent_expects_are_silent() {
    assert!(scan_source(
        "expect(job.timeoutMinutes).toBeDefined(); expect(retries).toBe(3)\n",
        "{}"
    )
    .is_empty());
}

#[test]
fn yaml_number_must_consume_the_scalar() {
    assert!(scan_source("timeout-minutes: 15m\n", "{}").is_empty());
    assert!(scan_source("timeout-minutes: '15m'\n", "{}").is_empty());
    assert_eq!(scan_source("timeout-minutes: 15\n", "{}").len(), 1);
}

#[test]
fn negated_equality_is_a_finding() {
    assert_eq!(
        scan_source("expect(job.timeoutMinutes).not.toBe(10)\n", "{}").len(),
        1
    );
    assert_eq!(
        scan_source("expect(job.timeoutMinutes).not.toEqual(8)\n", "{}").len(),
        1
    );
    assert_eq!(
        scan_source("expect(job.timeoutMinutes).not.toStrictEqual(10)\n", "{}").len(),
        1
    );
}

#[test]
fn allow_entry_default_is_empty() {
    let allow = AllowEntry::default();
    let cloned = allow.clone();
    assert!(cloned.file.is_empty());
    assert!(cloned.text.is_empty());
    assert!(cloned.reason.is_empty());
}

#[test]
fn matching_allow_suppresses_without_a_legacy_stale_reporter() {
    let allow_yaml = "allow:\n  - file: .github/workflows/ci.test.mts\n    text: 'expect(job.timeoutMinutes).toBe(10)'\n    reason: fixture\n";
    assert!(scan_source("expect(job.timeoutMinutes).toBe(10)\n", allow_yaml).is_empty());
    let stale = scan_source("expect(job.timeoutMinutes).toBe(99)\n", allow_yaml);
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert!(stale.iter().all(|f| !f.message.contains("stale")));
}
