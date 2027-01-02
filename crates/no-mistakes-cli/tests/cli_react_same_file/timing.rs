use super::{Command, PathBuf};
use serde_json::Value;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/timing-gaps/fixture")
}

fn analyze(file: &str) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["react", "analyze", file, "--json", "--root"])
        .arg(fixture_root())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{file}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn assert_rows(file: &str, expected: &[(&str, &[&str], Option<&str>)]) {
    let rows = analyze(file);
    assert_eq!(rows.len(), expected.len(), "{file}: {rows:?}");
    for (name, expected_fetches, expected_reason) in expected {
        let row = rows
            .iter()
            .find(|r| r["name"] == *name)
            .unwrap_or_else(|| panic!("{file}: missing component {name}"));
        let shapes: Vec<_> = row["fetches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["shape"].as_str().unwrap())
            .collect();
        assert_eq!(shapes, *expected_fetches, "{file}#{name}: {row}");
        assert_eq!(
            row["inheritedFromChildren"]["incompleteFiles"][0]["reason"].as_str(),
            *expected_reason,
            "{file}#{name}: {row}"
        );
    }
}

#[test]
fn reassigned_callbacks_follow_every_write_and_keep_deferred_quiet() {
    assert_rows(
        "ReassignedCallbacks.tsx",
        &[
            ("Earlier", &[], Some("missing-facts")),
            ("NamedThreeWrites", &[], Some("missing-facts")),
            ("FourWrites", &[], Some("missing-facts")),
            ("DeclaredReassigned", &[], Some("missing-facts")),
            ("EarlierWithArg", &[], Some("missing-facts")),
            ("Aliased", &[], Some("missing-facts")),
            ("Conditional", &[], Some("missing-facts")),
            ("ShadowedQuiet", &[], None),
            ("ShadowedOuterLoad", &[], Some("missing-facts")),
            ("WrappedArrow", &[], Some("missing-facts")),
            ("WrappedHelper", &[], Some("missing-facts")),
            ("WrappedOpaque", &[], Some("missing-facts")),
            ("DeferredEvent", &[], None),
            ("DeferredInline", &[], None),
            ("DeferredArgHelper", &[], None),
        ],
    );
}

#[test]
fn reassigned_factories_follow_chained_calls() {
    assert_rows(
        "ReassignedFactories.tsx",
        &[
            ("FactoryTwoWrites", &[], Some("missing-facts")),
            ("FactoryThreeWrites", &[], Some("missing-facts")),
            ("AliasedFactory", &[], Some("missing-facts")),
            ("AliasedProduct", &[], Some("missing-facts")),
            ("ConditionalFactory", &[], Some("missing-facts")),
            ("ReassignedMemberFactory", &[], Some("missing-facts")),
            ("ShadowedFactory", &[], None),
            ("FactoryWithArg", &[], Some("missing-facts")),
            ("WrappedFactory", &[], Some("missing-facts")),
            ("DeferredFactory", &[], None),
        ],
    );
}

#[test]
fn use_callback_values_resolve_fetches_and_preserve_uncertainty() {
    assert_rows(
        "UseCallbackValues.tsx",
        &[
            ("DirectRef", &["GET /callback"], None),
            ("FactoryCall", &["GET /callback"], None),
            ("Aliased", &["GET /callback"], None),
            ("Conditional", &[], Some("missing-facts")),
            ("ReassignedInput", &[], Some("missing-facts")),
            ("ReassignedBinding", &[], Some("missing-facts")),
            ("AssignedUseCallback", &[], Some("missing-facts")),
            ("ShadowedLocal", &[], None),
            ("ShadowedInHelper", &["GET /callback"], None),
            ("WrappedFactory", &["GET /callback"], None),
            ("WrappedCall", &["GET /callback"], None),
            ("WrappedHelper", &["GET /callback"], None),
            ("DeferredEvent", &[], None),
            ("DeferredEffect", &[], None),
        ],
    );
}

#[test]
fn constructor_members_resolve_param_props_and_keep_other_writes_uncertain() {
    assert_rows(
        "ConstructorMembers.tsx",
        &[
            ("ParamProp", &["GET /load"], None),
            ("AssignedProp", &[], Some("missing-facts")),
            ("ObjectAssignLiteral", &[], Some("missing-facts")),
            ("ObjectAssignSpread", &[], Some("missing-facts")),
            ("ComputedAssign", &[], Some("missing-facts")),
            ("InheritedParamProp", &["GET /load"], None),
            ("InheritedWithCtor", &[], Some("missing-facts")),
            ("ThisMethodCall", &[], Some("missing-facts")),
            ("AliasedInstance", &["GET /load"], None),
            ("AliasedMethod", &["GET /load"], None),
            ("AliasedAssignedMethod", &[], Some("missing-facts")),
            ("ConditionalInstance", &[], Some("missing-facts")),
            ("ConditionalCtorArg", &[], Some("missing-facts")),
            ("CallApplyBind", &[], Some("missing-facts")),
            ("ParamDefault", &[], Some("missing-facts")),
            ("ReassignedInstance", &[], Some("missing-facts")),
            ("ReassignedCtorArg", &[], Some("missing-facts")),
            ("ShadowedClass", &[], None),
            ("ShadowedFetch", &["GET /load"], None),
            ("WrappedCtorArg", &["GET /load"], None),
            ("WrappedHelper", &["GET /load"], None),
            ("WrappedArrow", &["GET /load"], None),
            // Inline `new ParamItem(doFetch)` leaves `doFetch` unhandled because
            // constructor arguments are not bound during `expand`.
            ("DeferredMember", &[], Some("missing-facts")),
            ("SafeParamProp", &[], None),
            ("SafeAssignedProp", &[], None),
        ],
    );
}

#[test]
fn unrelated_constructor_members_stay_quiet() {
    assert_rows(
        "ConstructorUnrelated.tsx",
        &[
            ("OtherFetch", &["GET /other"], None),
            ("SafeCaller", &[], None),
            ("SafeBuiltin", &[], None),
        ],
    );
}

#[test]
fn constructor_param_prop_fails_assert_no_fetch() {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "react",
            "check",
            "ConstructorParamCheck.tsx",
            "--assert-no-fetch",
            "--json",
            "--profile",
            "ci",
            "--root",
        ])
        .arg(fixture_root())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["component"], "Page");
    assert_eq!(rows[0]["rule"], "assert-no-fetch");
    assert_eq!(rows[0]["detail"], "GET /load");
}

#[test]
fn reassigned_jsx_tags_follow_earlier_values() {
    assert_rows(
        "ReassignedJsx.tsx",
        &[
            ("ReassignedTag", &[], Some("missing-facts")),
            ("ReassignedNamespaceTag", &[], Some("missing-facts")),
            ("NamespaceWithReassignedMember", &[], Some("missing-facts")),
            ("NamespaceSiblingQuiet", &[], None),
            ("DeferredReassignedTag", &[], None),
        ],
    );
}

#[test]
fn dynamic_constructor_write_keeps_unrelated_receivers_quiet() {
    assert_rows(
        "DynamicCtorUnrelated.tsx",
        &[
            ("SafeUnrelated", &[], None),
            ("BagCall", &[], Some("missing-facts")),
        ],
    );
}

#[test]
fn constructor_writes_override_declared_fields_and_methods() {
    assert_rows(
        "ConstructorOverrides.tsx",
        &[
            ("FieldOverride", &[], Some("missing-facts")),
            ("MethodOverride", &[], Some("missing-facts")),
            ("DynamicFieldOverride", &[], Some("missing-facts")),
            ("ThisFieldOverride", &[], Some("missing-facts")),
            ("SafeFieldOverride", &[], None),
            ("SafeMethodOverride", &[], None),
        ],
    );
}

#[test]
fn review_edge_cases_preserve_captures_this_aliases_and_derived_fields() {
    assert_rows(
        "ReviewEdgeCases.tsx",
        &[
            ("ConflictingCapturesSecond", &[], Some("missing-facts")),
            // Both `GET /edge` and `missing-facts` are reported because the
            // conflicting factory capture marks `pending.incomplete` while
            // checking the file's other fetch (`fetch("/ctor-alias")`).
            (
                "ConflictingCapturesFirst",
                &["GET /edge"],
                Some("missing-facts"),
            ),
            ("CtorThisAlias", &[], Some("missing-facts")),
            ("CtorThisAliasSafe", &[], None),
            ("MethodParamThisAlias", &[], Some("missing-facts")),
            ("DerivedConditionalField", &[], Some("missing-facts")),
            ("DerivedSafeField", &[], None),
            ("DerivedProtoMethod", &[], Some("missing-facts")),
        ],
    );
}

#[test]
fn constructor_spread_arguments_keep_post_spread_unknown_and_pre_spread_exact() {
    assert_rows(
        "ConstructorSpread.tsx",
        &[
            ("ParamSpreadBefore", &[], Some("missing-facts")),
            ("ParamSpreadAt", &[], Some("missing-facts")),
            ("ParamSpreadAfterFetch", &["GET /orders"], None),
            ("ParamSpreadAfterSafe", &[], None),
            ("ParamSpreadBeforeDeferred", &[], None),
            ("AssignedSpreadBefore", &[], Some("missing-facts")),
            ("AssignedSpreadAt", &[], Some("missing-facts")),
            ("AssignedDefaultSpreadBefore", &[], Some("missing-facts")),
            ("AssignedDefaultSpreadAfterSafe", &[], None),
            ("AssignedClosureSpreadBefore", &[], Some("missing-facts")),
            ("AssignedWrappedSpreadBefore", &[], Some("missing-facts")),
            (
                "AssignedWrappedAliasSpreadBefore",
                &[],
                Some("missing-facts"),
            ),
            ("AssignedWrappedAliasSpreadAfterSafe", &[], None),
            ("AssignedJsxSpreadBefore", &[], Some("missing-facts")),
            ("AssignedJsxSpreadAfterSafe", &[], None),
            ("AssignedJsxSpreadBeforeDeferred", &[], None),
            ("AssignedSpreadAfterFetch", &[], Some("missing-facts")),
            ("AssignedSpreadAfterSafe", &[], None),
            ("AssignedExtraParamSpreadAfterSafe", &[], None),
            ("AssignedSpreadBeforeDeferred", &[], None),
        ],
    );
}

#[test]
fn constructor_spread_check_fixture_matches_expected_results() {
    assert_rows(
        "ConstructorSpreadCheck.tsx",
        &[
            ("ParamBefore", &[], Some("missing-facts")),
            ("ParamAfter", &["GET /orders"], None),
            ("AssignedBefore", &[], Some("missing-facts")),
            ("AssignedAfterSafe", &[], None),
        ],
    );
}

#[test]
fn deep_path_drops_mark_callee_incomplete_while_seen_paths_stay_quiet() {
    assert_rows(
        "DeepPathTiming.tsx",
        &[
            ("DeepPathFallback", &[], Some("missing-facts")),
            ("DeepPathDeferred", &[], None),
            ("SeenPathStaysQuiet", &[], None),
            ("SelfAssignedSeenStaysQuiet", &[], None),
        ],
    );
}

#[test]
fn deferred_jsx_member_miss_keeps_deferred_timing() {
    assert_rows(
        "DeferredJsxMember.tsx",
        &[
            ("DeferredJsxMemberMiss", &[], None),
            ("RenderJsxMemberMiss", &[], Some("missing-facts")),
        ],
    );
}
