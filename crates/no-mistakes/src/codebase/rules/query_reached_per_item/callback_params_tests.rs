use super::super::RULE_ID;
use super::exact_local_callable;

#[test]
fn callback_param_edge_cases_handle_defaults_members_mutations_and_exemptions() {
    assert!(
        exact_local_callable(
            &crate::codebase::ts_source::facts::TsFileFacts::default(),
            "missing",
            0,
        )
        .is_none()
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/callback-param-edge-cases");
    let findings = crate::codebase::rules::run_check(&root, None, None).unwrap();
    let entries: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == RULE_ID)
        .map(|finding| (finding.file.as_str(), finding.line, finding.target.as_deref()))
        .collect();
    assert_eq!(
        entries,
        vec![
            (
                "src/entry.mjs",
                27,
                Some("postgres: runDefaultOmitted → forEachWithDefault → writeRow")
            ),
            (
                "src/entry.mjs",
                31,
                Some("postgres: runDefaultUndefined → forEachWithDefault → writeRow")
            ),
            (
                "src/entry.mjs",
                39,
                Some("postgres: runNestedMember → forEachWithDefault → api.v1.write")
            ),
            (
                "src/entry.mjs",
                51,
                Some("audit: runNonExemptedAudit → forwardToExempted → writeAudit")
            ),
            (
                "src/entry.mjs",
                59,
                Some("postgres: runFactoryDirty → <unknown> → writeRow")
            ),
            (
                "src/entry.mjs",
                67,
                Some("postgres: runLocalHelperDirty → batchViaLocalHelper → writeRow")
            ),
            (
                "src/entry.mjs",
                83,
                Some("postgres: runNamedIteratorDirty → batchViaNamedIteratorStep → writeRow")
            ),
            (
                "src/entry.mjs",
                124,
                Some("audit: runViaExemptedLocalAudit → outerViaExemptedLocal → writeAudit")
            ),
            (
                "src/entry.mjs",
                128,
                Some("postgres: runImportedObjectMethod → forEachWithDefault → repo/save → writeRow")
            ),
            (
                "src/entry.mjs",
                148,
                Some("postgres: runConditionalCallback → forEachWithDefault → runConditionalCallback/<anonymous:1> → writeRow")
            ),
            (
                "src/entry.mjs",
                159,
                Some("postgres: runStaticAliasImport → forEachWithDefault → aliasWrite")
            ),
            (
                "src/helpers.mjs",
                84,
                Some("postgres: outerWithClean → innerWithOwnQuery → writeRow")
            ),
            (
                "src/helpers.mjs",
                109,
                Some("postgres: saveCustomMapHandler → saveCustomMapHandler/step → cb")
            ),
            (
                "src/helpers.mjs",
                132,
                Some("postgres: batchUncalledIterPlusDirect/uncalled → batchUncalledIterPlusDirect/step → cb")
            ),
            (
                "src/ts_entry.mts",
                11,
                Some("postgres: batchAssertedNamed → batchAssertedNamed/step → cb")
            ),
            (
                "src/ts_entry.mts",
                15,
                Some("postgres: runAssertedArrow → batchAssertedArrow → writeRow")
            ),
            (
                "src/ts_entry.mts",
                19,
                Some("postgres: runAssertedNamed → batchAssertedNamed → writeRow")
            ),
            (
                "src/ts_legacy.ts",
                7,
                Some("postgres: batchAngleAssertedNamed → batchAngleAssertedNamed/step → cb")
            ),
            (
                "src/ts_legacy.ts",
                11,
                Some("postgres: runAngleAssertedNamed → batchAngleAssertedNamed → writeRow")
            ),
        ],
        "{findings:#?}"
    );
}
