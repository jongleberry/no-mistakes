use super::*;
use crate::test_support::fixture_text;

fn parse_fixture(name: &str) -> Result<Vec<SwiftResolvedPin>, SwiftResolvedDiagnostic> {
    parse_resolved_pins(&fixture_text(format!(
        "fixtures/test-plan/swift-resolved/fixture/{name}"
    )))
}

const BASE: &str = "base.json";
const FORMATTING_ONLY: &str = "formatting-only.json";
const VERSION_CHANGED: &str = "version-changed.json";
const REVISION_CHANGED: &str = "revision-changed.json";
const CHECKSUM_CHANGED: &str = "checksum-changed.json";
const ADDED: &str = "added.json";
const REMOVED: &str = "removed.json";
const MALFORMED: &str = "malformed.json";
const UNSUPPORTED_SCHEMA: &str = "unsupported-schema.json";

#[test]
fn pins_diff_on_version_revision_checksum_add_remove_and_ignore_formatting() {
    let base = parse_fixture(BASE).unwrap();
    let same = parse_fixture(FORMATTING_ONLY).unwrap();
    assert!(diff_resolved_pins(&base, &same).is_empty());
    for changed in [VERSION_CHANGED, REVISION_CHANGED, CHECKSUM_CHANGED] {
        assert_eq!(
            diff_resolved_pins(&base, &parse_fixture(changed).unwrap()),
            ["example"]
        );
    }
    assert_eq!(
        diff_resolved_pins(&base, &parse_fixture(ADDED).unwrap()),
        ["added"]
    );
    assert_eq!(
        diff_resolved_pins(&base, &parse_fixture(REMOVED).unwrap()),
        ["removed"]
    );
}

#[test]
fn pins_reject_malformed_and_unsupported_resolved_schemas() {
    assert_eq!(
        parse_fixture(MALFORMED).unwrap_err(),
        SwiftResolvedDiagnostic::Malformed
    );
    assert_eq!(
        parse_fixture(UNSUPPORTED_SCHEMA).unwrap_err(),
        SwiftResolvedDiagnostic::UnsupportedSchema
    );
}
