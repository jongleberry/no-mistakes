use super::SqlResidualReason;
use std::collections::BTreeSet;

#[test]
fn every_reason_round_trips_and_has_a_plain_sentence() {
    let mut codes = BTreeSet::new();
    for &reason in SqlResidualReason::ALL {
        let code = reason.code();
        assert!(codes.insert(code), "duplicate code: {code}");
        assert_eq!(SqlResidualReason::parse_code(code), Some(reason));
        let explanation = reason.explanation();
        assert!(!explanation.is_empty(), "{reason:?} has empty explanation");
        assert!(
            !explanation.contains("unanalyzableSql: ignore"),
            "{reason:?} advises legacy unanalyzableSql: ignore: {explanation}"
        );
        if code.contains('-') && !code.contains(' ') {
            assert!(
                !explanation.contains(code),
                "{reason:?} explanation leaks its code {code}: {explanation}"
            );
        }
    }
    assert_eq!(SqlResidualReason::parse_code("not-a-known-code"), None);
}
