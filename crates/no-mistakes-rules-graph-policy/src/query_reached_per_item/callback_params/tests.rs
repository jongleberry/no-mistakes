use super::super::{NodeId, RULE_ID};
use super::{exact_local_callable, is_reassigned_local, node_callable_key, ArgOutcome};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, ValueBinding, ValueExpression,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;

#[test]
fn callback_param_edge_cases_handle_defaults_members_mutations_and_exemptions() {
    crate::tests::ensure_installed();
    assert!(exact_local_callable(
        &no_mistakes_core::codebase::ts_source::facts::TsFileFacts::default(),
        "missing",
        0,
    )
    .is_none());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/callback-param-edge-cases");
    let findings = no_mistakes_core::codebase::rules::run_check(&root, None, None).unwrap();
    let entries: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == RULE_ID)
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        entries,
        vec![
            (
                "src/barrel_entry.mjs",
                17,
                Some("postgres: runRenamedReexport → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                21,
                Some("postgres: runStarReexport → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                33,
                Some("postgres: runReexportedDefault → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                37,
                Some("postgres: runImportedThenExported → forEachWithDefault → cb (src/helpers.mjs:4) → repo/save → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                45,
                Some("postgres: runNamespaceMember → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs", 63,
                Some("postgres: runNullishDefault → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                75,
                Some("postgres: runDefaultImportMember → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/barrel_entry.mjs",
                79,
                Some("postgres: runDefaultImportCallback → forEachWithDefault → cb (src/helpers.mjs:4) → defaultWrite → writeRow")
            ),
            (
                "src/entry.mjs",
                27,
                Some("postgres: runDefaultOmitted → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/entry.mjs",
                31,
                Some("postgres: runDefaultUndefined → forEachWithDefault → cb (src/helpers.mjs:4) → writeRow")
            ),
            (
                "src/entry.mjs",
                39,
                Some("postgres: runNestedMember → forEachWithDefault → cb (src/helpers.mjs:4) → api.v1.write")
            ),
            (
                "src/entry.mjs",
                51,
                Some("audit: runNonExemptedAudit → forwardToExempted → exemptedForwarder → cb (src/helpers.mjs:8) → writeAudit")
            ),
            (
                "src/entry.mjs",
                59,
                Some("postgres: runFactoryDirty → <unknown> → cb (src/helpers.mjs:16) → writeRow")
            ),
            (
                "src/entry.mjs",
                67,
                Some("postgres: runLocalHelperDirty → batchViaLocalHelper → cb (src/helpers.mjs:22) → writeRow")
            ),
            (
                "src/entry.mjs",
                83,
                Some("postgres: runNamedIteratorDirty → batchViaNamedIteratorStep → cb (src/helpers.mjs:37) → writeRow")
            ),
            (
                "src/entry.mjs",
                124,
                Some("audit: runViaExemptedLocalAudit → outerViaExemptedLocal → cb (src/helpers.mjs:95) → writeAudit")
            ),
            (
                "src/entry.mjs",
                128,
                Some("postgres: runImportedObjectMethod → forEachWithDefault → cb (src/helpers.mjs:4) → repo/save → writeRow")
            ),
            (
                "src/entry.mjs",
                148,
                Some("postgres: runConditionalCallback → forEachWithDefault → cb (src/helpers.mjs:4) → runConditionalCallback/<anonymous:1> → writeRow")
            ),
            (
                "src/entry.mjs",
                159,
                Some("postgres: runStaticAliasImport → forEachWithDefault → cb (src/helpers.mjs:4) → aliasWrite")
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
                Some("postgres: runAssertedArrow → batchAssertedArrow → cb (src/ts_entry.mts:6) → writeRow")
            ),
            (
                "src/ts_entry.mts",
                19,
                Some("postgres: runAssertedNamed → batchAssertedNamed → cb (src/ts_entry.mts:10) → writeRow")
            ),
            (
                "src/ts_legacy.ts",
                7,
                Some("postgres: batchAngleAssertedNamed → batchAngleAssertedNamed/step → cb")
            ),
            (
                "src/ts_legacy.ts",
                11,
                Some("postgres: runAngleAssertedNamed → batchAngleAssertedNamed → cb (src/ts_legacy.ts:6) → writeRow")
            ),
        ],
        "{findings:#?}"
    );
}

#[test]
fn invalidated_bindings_count_as_reassigned_locals() {
    crate::tests::ensure_installed();
    let mut ts = TsFileFacts::default();
    ts.value_flow.bindings.push(ValueBinding {
        immutable: false,
        owner: None,
        name: "cb".to_string(),
        scope: 0,
        declared_at: 0,
        repeated: false,
        invalidated_at: Some(4),
        mutation_contexts: Default::default(),
        value: ValueExpression::Unknown,
    });
    assert!(is_reassigned_local(&ts, "cb", 0));
    assert!(!is_reassigned_local(&ts, "other", 0));
}

#[test]
fn excluded_nodes_are_not_collected_and_non_symbol_nodes_have_no_callable_key() {
    crate::tests::ensure_installed();
    let node = NodeId::callable("a.mjs", "f", CallableId(1));
    let mut out = ArgOutcome::default();
    out.push_node(std::slice::from_ref(&node), node.clone());
    assert!(out.arg_nodes.is_empty());
    out.push_node(&[], node);
    assert_eq!(out.arg_nodes.len(), 1);

    let facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    assert!(node_callable_key(&facts, &NodeId::file("a.mjs")).is_none());
    assert_eq!(
        node_callable_key(&facts, &NodeId::callable("a.mjs", "f", CallableId(2))),
        Some((std::path::PathBuf::from("a.mjs"), CallableId(2)))
    );
}
