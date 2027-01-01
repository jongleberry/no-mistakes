use super::{recursion::RecursionVerdict, RULE_ID};
use no_mistakes_core::codebase::dependencies::extract::{
    LiteralVal, ParamGuardKind, RecursiveArgProof,
};

fn recursion_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/recursion")
}

#[test]
fn recursion_option_reports_repeating_sinks_and_defaults_to_false() {
    crate::tests::ensure_installed();
    assert!(matches!(
        RecursionVerdict::OnceOnly,
        RecursionVerdict::OnceOnly
    ));
    let root = recursion_root();
    let run = |config: &str| {
        no_mistakes_core::codebase::rules::run_check(&root, Some(&root.join(config)), None)
            .unwrap()
            .into_iter()
            .filter(|finding| finding.rule == RULE_ID)
            .collect::<Vec<_>>()
    };
    let default = run(".no-mistakes.yml");
    let off = run("off.yml");
    let on = run("on.yml");
    let exempt_cursor = run("on-exempt-cursor.yml");
    assert_eq!(default, off);
    assert_eq!(
        off.iter()
            .map(|f| (f.file.as_str(), f.line))
            .collect::<Vec<_>>(),
        [("src/direct.mts", 4)]
    );
    for (file, line, callee) in [
        ("src/direct.mts", 10, "viaRecursion"),
        ("src/mutual-a.mts", 7, "stepB"),
        ("src/mutual-b.mts", 5, "stepA"),
        ("src/paging.mts", 11, "readPages"),
        ("src/paging.mts", 21, "readPagesCountdown"),
        ("src/paging.mts", 31, "readPagesLiteralCap"),
        // Point 1: mutual recursion guard mismatch must NOT be dropped as once-only.
        ("src/mutual-guard-a.mts", 10, "guardStepB"),
        ("src/mutual-guard-b.mts", 4, "guardStepA"),
        // Point 2: spread/computed key after property must NOT be dropped as once-only.
        ("src/proofs.mts", 9, "spreadOverwrite"),
        ("src/proofs.mts", 20, "computedOverwrite"),
        // Point 3: passing undefined to defaulted param uses default (retry = true).
        ("src/proofs.mts", 27, "defaultRetry"),
        // Point 4: != null is non-nullish, not truthy; 0 is non-null.
        ("src/proofs.mts", 34, "nonNullZero"),
        // Reassigned or updated guarded parameters invalidate once-only proofs.
        ("src/proofs.mts", 42, "reassignedRetry"),
        ("src/proofs.mts", 50, "updatedAttempt"),
        ("src/proofs.mts", 61, "reassignedOptsMember"),
    ] {
        assert!(
            on.iter()
                .any(|f| f.file == file && f.line == line && f.import.as_deref() == Some(callee)),
            "missing expected finding {file}:{line} ({callee}): {on:#?}"
        );
    }
    // Quiet cases: once-only tx/retry/options/omit-refresh/early-return-sink + no-sink.
    assert!(
        !on.iter().any(|f| f.file == "src/once.mts"),
        "expected once.mts to stay quiet: {on:#?}"
    );
    assert!(
        !on.iter().any(|f| f.file == "src/no-sink.mts"),
        "expected no-sink.mts to stay quiet: {on:#?}"
    );
    assert!(
        !exempt_cursor.iter().any(|f| f.file == "src/paging.mts"),
        "expected paging.mts to be exempt under on-exempt-cursor.yml: {exempt_cursor:#?}"
    );
}

#[test]
fn recursion_facts_are_only_collected_when_requested() {
    crate::tests::ensure_installed();
    let file = recursion_root().join("src/direct.mts");
    let facts_off = no_mistakes_core::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&file),
        no_mistakes_core::codebase::ts_source::facts::TsFactPlan {
            per_item_calls: true,
            query_chunk_proofs: true,
            ..no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports()
        },
    );
    assert!(
        facts_off
            .get(&file)
            .unwrap()
            .recursion_facts
            .call_facts
            .is_empty(),
        "recursion_facts should stay empty when plan.recursion_facts is false"
    );
    let facts_on = no_mistakes_core::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&file),
        no_mistakes_core::codebase::ts_source::facts::TsFactPlan {
            per_item_calls: true,
            query_chunk_proofs: true,
            recursion_facts: true,
            ..no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports()
        },
    );
    assert!(
        !facts_on
            .get(&file)
            .unwrap()
            .recursion_facts
            .call_facts
            .is_empty(),
        "recursion_facts should populate when plan.recursion_facts is true"
    );
}

#[test]
fn guard_evaluate_table() {
    use LiteralVal as L;
    use ParamGuardKind as G;
    use RecursiveArgProof as P;
    let obj = P::ObjectWithProp(vec![]);
    let tnn = P::TruthyNonNullish;
    let nan = P::Literal(L::num(f64::NAN));
    let zero = P::Literal(L::num(0.0));
    let one = P::Literal(L::num(1.0));
    let zero_bits = 0.0f64.to_bits();
    let cases = [
        // Opaque stays None for every guard kind.
        (G::Truthy, P::Opaque, None),
        (G::Falsy, P::Opaque, None),
        (G::Nullish, P::Opaque, None),
        (G::NonNullish, P::Opaque, None),
        (G::EqLiteral(L::Null), P::Opaque, None),
        (G::NeqLiteral(L::Null), P::Opaque, None),
        (G::Lt(zero_bits), P::Opaque, None),
        // Truthy / Falsy.
        (G::Truthy, obj.clone(), Some(true)),
        (G::Falsy, obj.clone(), Some(false)),
        (G::Truthy, tnn.clone(), Some(true)),
        (G::Falsy, tnn.clone(), Some(false)),
        (G::Truthy, zero.clone(), Some(false)),
        (G::Falsy, zero.clone(), Some(true)),
        (G::Truthy, one.clone(), Some(true)),
        (G::Truthy, P::Literal(L::Str("".into())), Some(false)),
        (G::Truthy, P::Literal(L::Str("x".into())), Some(true)),
        (G::Truthy, P::Literal(L::Bool(true)), Some(true)),
        (G::Truthy, P::Literal(L::Bool(false)), Some(false)),
        // Nullish / NonNullish (`== null` / `!= null`).
        (G::Nullish, obj.clone(), Some(false)),
        (G::NonNullish, obj.clone(), Some(true)),
        (G::Nullish, tnn.clone(), Some(false)),
        (G::NonNullish, tnn.clone(), Some(true)),
        (G::Nullish, P::Literal(L::Null), Some(true)),
        (G::NonNullish, P::Literal(L::Null), Some(false)),
        (G::Nullish, P::Literal(L::Undefined), Some(true)),
        (G::NonNullish, zero.clone(), Some(true)),
        (G::Nullish, zero.clone(), Some(false)),
        // EqLiteral / NeqLiteral.
        (G::EqLiteral(L::Bool(true)), obj.clone(), Some(false)),
        (G::NeqLiteral(L::Bool(true)), obj.clone(), Some(true)),
        (G::EqLiteral(L::Bool(false)), tnn.clone(), Some(false)),
        (G::NeqLiteral(L::Null), tnn.clone(), Some(true)),
        (G::EqLiteral(L::Bool(true)), tnn.clone(), None),
        (G::NeqLiteral(L::Bool(true)), tnn.clone(), None),
        (G::EqLiteral(L::num(1.0)), one.clone(), Some(true)),
        (G::EqLiteral(L::num(1.0)), zero.clone(), Some(false)),
        // NaN comparisons.
        (G::Lt(zero_bits), nan.clone(), Some(false)),
        (G::Lte(zero_bits), nan.clone(), Some(false)),
        (G::Gt(zero_bits), nan.clone(), Some(false)),
        (G::Gte(zero_bits), nan.clone(), Some(false)),
        (G::EqLiteral(L::num(f64::NAN)), nan.clone(), Some(false)),
        (G::NeqLiteral(L::num(f64::NAN)), nan.clone(), Some(true)),
        // Non-numeric values for numeric comparisons stay None.
        (G::Lt(zero_bits), P::Literal(L::Str("x".into())), None),
        (G::Lt(zero_bits), obj, None),
        (G::Lt(zero_bits), tnn, None),
        // Normal numeric comparison.
        (G::Lt(zero_bits), P::Literal(L::num(-1.0)), Some(true)),
        (G::Gte(zero_bits), zero, Some(true)),
    ];
    for (guard, proof, expected) in cases {
        assert_eq!(guard.evaluate(&proof), expected, "{guard:?} on {proof:?}");
        assert_eq!(guard.is_satisfied_by(&proof), expected == Some(true));
        assert_eq!(guard.is_falsified_by(&proof), expected == Some(false));
    }
}
