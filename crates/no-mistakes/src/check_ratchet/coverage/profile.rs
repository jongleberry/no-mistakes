use crate::check_ratchet::fingerprint;
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
use std::collections::BTreeMap;

pub(super) fn embedded_sql_scopes(
    plan: &CheckFactPlan,
) -> BTreeMap<String, (EmbeddedSqlOptions, Vec<EmbeddedSqlRuleScan>)> {
    plan.embedded_sql_rule_ids
        .iter()
        .flat_map(|(profile, scans)| {
            let (heads, full): (Vec<_>, Vec<_>) = scans
                .iter()
                .cloned()
                .partition(EmbeddedSqlRuleScan::is_annotation_head);
            [
                (
                    annotation_head_profile_id(profile),
                    (profile.as_ref().clone(), heads),
                ),
                (profile_id(profile, false), (profile.as_ref().clone(), full)),
            ]
        })
        .collect()
}

#[doc(hidden)]
pub fn profile_id(profile: &EmbeddedSqlOptions, low_effort: bool) -> String {
    projection_id(profile, if low_effort { "low" } else { "max" })
}

#[doc(hidden)]
pub fn annotation_head_profile_id(profile: &EmbeddedSqlOptions) -> String {
    projection_id(profile, "annotation-head")
}

fn projection_id(profile: &EmbeddedSqlOptions, projection: &str) -> String {
    let mut parts = vec!["v1".to_string(), projection.to_string()];
    push_text(&mut parts, "importSpecifier", &profile.import_specifier);
    push_list(&mut parts, "executorNames", &profile.executor_names);
    if profile.executor_syntax != Default::default() {
        push_text(
            &mut parts,
            "executorSyntax",
            &format!("{:?}", profile.executor_syntax),
        );
    }
    push_list(
        &mut parts,
        "excludeExecutorNames",
        &profile.exclude_executor_names,
    );
    push_list(
        &mut parts,
        "executorFactoryNames",
        &profile.executor_factory_names,
    );
    push_list(
        &mut parts,
        "executorTypeNames",
        &profile.executor_type_names,
    );
    push_list(
        &mut parts,
        "transactionExecutorTypeNames",
        &profile.transaction_executor_type_names,
    );
    push_list(
        &mut parts,
        "executorOptionProperties",
        &profile.executor_option_properties,
    );
    push_tags(&mut parts, "trustedSqlTags", &profile.trusted_sql_tags);
    push_tags(&mut parts, "rawSqlTags", &profile.raw_sql_tags);
    push_assertions(&mut parts, &profile.sql_identifier_assertions);
    for function in &profile.library_functions {
        parts.push(format!(
            "libraryFunctions={}:{:?}",
            function.name, function.statement_argument
        ));
    }
    push_list(
        &mut parts,
        "sqlLiteralHelpers",
        &profile.sql_literal_helpers,
    );
    // `followCallableTransactions` is left out so that saved baselines keep
    // matching. Only `postgres-lock-written-rows-only` sets it, and the two
    // other rules that track transaction helpers always have
    // `exactConstantOrigins`, so no two rules share an ID with other options.
    for (key, enabled) in [
        ("trackTransactionHelpers", profile.track_transaction_helpers),
        ("trackShareLockWrites", profile.track_share_lock_writes),
        (
            "trackRuntimeLoopAppends",
            profile.track_runtime_loop_appends,
        ),
        ("trackLookupKeyBindings", profile.track_lookup_key_bindings),
        ("trackRedundantPrelocks", profile.track_redundant_prelocks),
        ("exactConstantOrigins", profile.exact_constant_origins),
    ] {
        if enabled {
            parts.push(key.to_string());
        }
    }
    fingerprint(parts)
}

fn push_text(parts: &mut Vec<String>, key: &str, value: &str) {
    if !value.is_empty() {
        parts.push(key.to_string());
        parts.push(value.to_string());
    }
}

fn push_list(parts: &mut Vec<String>, key: &str, values: &[String]) {
    if !values.is_empty() {
        parts.push(format!("{key}:{}", values.len()));
        parts.extend(values.iter().cloned());
    }
}

fn push_tags(
    parts: &mut Vec<String>,
    key: &str,
    tags: &[crate::codebase::postgres_analysis::options::TrustedSqlTag],
) {
    if !tags.is_empty() {
        parts.push(format!("{key}:{}", tags.len()));
        for tag in tags {
            parts.push(tag.module.clone());
            parts.push(tag.name.clone());
        }
    }
}

fn push_assertions(
    parts: &mut Vec<String>,
    assertions: &[crate::codebase::postgres_analysis::options::SqlIdentifierAssertion],
) {
    if !assertions.is_empty() {
        parts.push(format!("sqlIdentifierAssertions:{}", assertions.len()));
        for assertion in assertions {
            parts.push(assertion.module.clone());
            parts.push(assertion.name.clone());
            parts.push(assertion.allowlist_argument.to_string());
        }
    }
}
