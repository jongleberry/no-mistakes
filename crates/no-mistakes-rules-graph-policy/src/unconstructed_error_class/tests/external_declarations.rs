use super::*;

// Output cases moved to cli_rra_snapshot_unconstructed_error_class.

#[test]
fn declaration_ancestry_audit_preserves_suppressed_channel() {
    crate::tests::ensure_installed();
    let root = fixture().parent().unwrap().join("declarations/fixture");
    for config in [
        ".no-mistakes.yml",
        "max.yml",
        "low.yml",
        "advise.yml",
        "ignore.yml",
    ] {
        let json = no_mistakes_core::test_support::check_json(
            serde_json::json!({"root":root,"config":root.join(config),"includeSuppressed":true})
                .to_string(),
        )
        .unwrap();
        let report: serde_json::Value = no_mistakes_core::test_support::without_hygiene_advisory_json(
            serde_json::from_str(&json).unwrap(),
        );
        assert_eq!(
            report["suppressed"].as_array().unwrap().len(),
            usize::from(config != "ignore.yml"),
            "{config}: {report}"
        );
    }
}
