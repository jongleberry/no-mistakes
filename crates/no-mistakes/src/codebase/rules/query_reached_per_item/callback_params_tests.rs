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
                26,
                Some("postgres: runDefaultOmitted → forEachWithDefault → writeRow")
            ),
            (
                "src/entry.mjs",
                30,
                Some("postgres: runDefaultUndefined → forEachWithDefault → writeRow")
            ),
            (
                "src/entry.mjs",
                38,
                Some("postgres: runNestedMember → forEachWithDefault → api.v1.write")
            ),
            (
                "src/entry.mjs",
                50,
                Some("audit: runNonExemptedAudit → forwardToExempted → writeAudit")
            ),
            (
                "src/entry.mjs",
                58,
                Some("postgres: runFactoryDirty → <unknown> → writeRow")
            ),
            (
                "src/entry.mjs",
                66,
                Some("postgres: runLocalHelperDirty → batchViaLocalHelper → writeRow")
            ),
            (
                "src/entry.mjs",
                82,
                Some("postgres: runNamedIteratorDirty → batchViaNamedIteratorStep → writeRow")
            ),
            (
                "src/entry.mjs",
                123,
                Some("audit: runViaExemptedLocalAudit → outerViaExemptedLocal → writeAudit")
            ),
            (
                "src/entry.mjs",
                127,
                Some("postgres: runImportedObjectMethod → forEachWithDefault → repo/save → writeRow")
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
        ],
        "{findings:#?}"
    );
}
