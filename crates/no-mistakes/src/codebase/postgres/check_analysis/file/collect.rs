use super::{annotation, embedded, heads, sql_identifier, PostgresFileFacts};
use crate::codebase::check_facts::{
    collect_with_postgres, CheckFactPlan, CheckFactVariant, CheckFileFacts,
};
use crate::codebase::postgres_analysis::{FileInput, FilePayload, RecoveryPath};
use std::{path::Path, sync::Arc};

pub(crate) fn collect_program(
    variant: &CheckFactVariant<'_>,
    input: FileInput<'_, '_>,
    owned_source: Option<Arc<str>>,
) -> CheckFileFacts {
    let FileInput {
        root,
        path,
        source,
        program,
        plan,
    } = input;
    let mut scoped_executors = Default::default();
    let embedded_sql =
        embedded::prepared_with_scopes(root, path, source, program, plan, &mut scoped_executors);
    let mut head_candidates = heads::candidates(plan, &embedded_sql);
    let (helpers, helper_candidates) = heads::helper_candidates(plan, &embedded_sql, program);
    head_candidates.extend(helper_candidates);
    let forwarded_sql_slots = heads::forwarded_sql_slots(plan, &embedded_sql);
    let loop_heads = (plan.query_annotation
        && !plan.query_annotation_heads
        && heads::has_annotation_executors(plan, &embedded_sql))
    .then(|| {
        crate::codebase::postgres::query_annotation::heads::prepare_loop_heads(
            program,
            source,
            !head_candidates.is_empty(),
            helpers,
            &forwarded_sql_slots,
        )
    })
    .flatten();
    let module_bindings = !head_candidates.is_empty() || loop_heads.is_some();
    let raw_sql_literals = crate::codebase::postgres::raw_sql_literals::collect_for_plan(
        root, path, source, program, plan,
    );
    let need_evidence = !embedded_sql.is_empty() || plan.postgres_importer_evidence;
    let importer_evidence = super::importer_evidence::collect(program, source, need_evidence);
    collect_with_postgres(variant, input, owned_source, module_bindings, |ts| {
        let query_annotation =
            annotation::collect(root, path, source, program, plan, &embedded_sql);
        let query_annotation_heads =
            (plan.query_annotation_heads || !head_candidates.is_empty() || loop_heads.is_some())
                .then(|| {
                    Arc::new(
                        crate::codebase::postgres::query_annotation::heads::collect_prepared(
                            program,
                            ts,
                            heads::call_spans(plan, &embedded_sql, forwarded_sql_slots.clone()),
                            &head_candidates,
                            plan.query_annotation_heads,
                            helpers,
                            loop_heads,
                        ),
                    )
                });
        let sql_identifier_syntax = sql_identifier::collect_with_scopes(
            root,
            path,
            source,
            program,
            ts,
            plan,
            &mut scoped_executors,
        );
        if embedded_sql.is_empty()
            && query_annotation.is_empty()
            && query_annotation_heads.is_none()
            && sql_identifier_syntax.is_none()
            && raw_sql_literals.is_empty()
            && importer_evidence.is_none()
        {
            return FilePayload::new();
        }
        let lock_reason_syntax = super::lock_syntax(&embedded_sql, source, program);
        let (ratchet_profiles, ratchet_calls) = ratchet_facts(
            root,
            path,
            source,
            program,
            plan,
            &embedded_sql,
            sql_identifier_syntax.as_ref(),
        );
        PostgresFileFacts {
            caller_alias: super::super::caller_alias::collect(program, !embedded_sql.is_empty()),
            ratchet_profiles,
            ratchet_calls,
            embedded_sql: share_profiles(embedded_sql),
            query_annotation,
            query_annotation_heads,
            lock_reason_syntax,
            sql_identifier_syntax: sql_identifier_syntax.unwrap_or_default(),
            raw_sql_literals,
            importer_evidence,
        }
        .into_payload()
    })
}

pub(crate) fn recover_program(input: FileInput<'_, '_>, recovery: RecoveryPath) -> FilePayload {
    let FileInput {
        root,
        path,
        source,
        program,
        plan,
    } = input;
    let embedded = || embedded::prepared_embedded_sql(root, path, source, program, plan);
    let invalid = || sql_identifier::invalid(root, path, source, program, plan);
    let (embedded_sql, sql_identifier_syntax) = match recovery {
        RecoveryPath::Single => (embedded(), invalid()),
        RecoveryPath::Variants => {
            let syntax = invalid();
            (embedded(), syntax)
        }
    };
    let (ratchet_profiles, ratchet_calls) = ratchet_facts(
        root,
        path,
        source,
        program,
        plan,
        &embedded_sql,
        Some(&sql_identifier_syntax),
    );
    PostgresFileFacts {
        lock_reason_syntax: super::lock_syntax(&embedded_sql, source, program),
        ratchet_profiles,
        ratchet_calls,
        embedded_sql: share_profiles(embedded_sql),
        sql_identifier_syntax,
        ..Default::default()
    }
    .into_payload()
}

/// Suppression, lock syntax and ratchet selection have consumed the rule IDs.
/// Keep the span policy in the comparison: relative projection can still use it.
/// Compare the complete result, since equal calls alone do not imply equal helpers.
fn share_profiles(
    profiles: Vec<(super::EmbeddedSqlOptions, super::EmbeddedSqlFileFacts)>,
) -> Vec<(super::EmbeddedSqlOptions, Arc<super::EmbeddedSqlFileFacts>)> {
    let mut shared: Vec<(_, Arc<_>)> = Vec::with_capacity(profiles.len());
    for (options, mut facts) in profiles {
        facts.postgres_rule_ids = Vec::new();
        let record = shared
            .iter()
            .find(|(_, prior)| **prior == facts)
            .map_or_else(|| Arc::new(facts), |(_, prior)| Arc::clone(prior));
        shared.push((options, record));
    }
    shared
}

fn ratchet_facts(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
    embedded_sql: &[(super::EmbeddedSqlOptions, super::EmbeddedSqlFileFacts)],
    sql_identifier_syntax: Option<&crate::codebase::postgres::sql_identifier_syntax::FileFacts>,
) -> (
    std::collections::BTreeMap<super::EmbeddedSqlOptions, (bool, bool)>,
    super::super::super::ratchet::CallFingerprints,
) {
    if !plan.baseline_ratchet {
        return Default::default();
    }
    let relative = crate::codebase::ts_source::relative_slash_path(root, path);
    let profiles = plan
        .embedded_sql_rule_ids
        .iter()
        .filter_map(|(profile, scans)| {
            crate::codebase::postgres_analysis::scans::ratchet_profile_scoped(
                scans, profile, path, &relative,
            )
            .map(|independent| (profile.clone(), independent))
        })
        .collect();
    let calls = super::super::super::ratchet::fingerprints(
        path,
        program,
        source,
        embedded_sql,
        sql_identifier_syntax,
    );
    (profiles, calls)
}

pub(crate) fn failed_source(root: &Path, path: &Path, plan: &CheckFactPlan) -> FilePayload {
    let low_applications =
        crate::codebase::check_facts::sql_source_prerequisites::planned_low_applications(
            root, path, plan,
        );
    if low_applications.is_empty() {
        return FilePayload::new();
    }
    PostgresFileFacts {
        sql_identifier_syntax: crate::codebase::postgres::sql_identifier_syntax::FileFacts {
            low_applications,
            ..Default::default()
        },
        ..Default::default()
    }
    .into_payload()
}
