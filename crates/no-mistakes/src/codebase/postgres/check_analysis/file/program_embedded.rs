use super::{CheckFactPlan, Path};
use crate::codebase::{postgres_analysis::FileInput, ts_source::SourceStore};
pub(super) mod file_queries;
mod suppressed;
use crate::codebase::postgres::embedded::{
    extract_with_scope_demand, scoped_bindings, SqlProjectionDemand,
};
use suppressed::Comments;

pub(crate) fn prepared_embedded_sql(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> Vec<(
    crate::codebase::postgres::EmbeddedSqlOptions,
    crate::codebase::postgres::EmbeddedSqlFileFacts,
)> {
    let mut scopes = Default::default();
    prepared_with_scopes(
        None,
        FileInput {
            root,
            path,
            source,
            program,
            plan,
        },
        &mut scopes,
    )
}

pub(super) fn prepared_with_scopes(
    file_queries: Option<&file_queries::FileQueries>,
    input: FileInput<'_, '_>,
    scopes: &mut crate::codebase::postgres::embedded::scoped_bindings::PreparedScopes,
) -> Vec<(
    crate::codebase::postgres::EmbeddedSqlOptions,
    crate::codebase::postgres::EmbeddedSqlFileFacts,
)> {
    let FileInput {
        root,
        path,
        source,
        program,
        plan,
    } = input;
    let mut profiles = plan.embedded_sql_options.clone();
    if plan.embedded_sql && profiles.is_empty() {
        profiles.push(crate::codebase::postgres::EmbeddedSqlOptions::default());
    }
    profiles.sort();
    profiles.dedup();
    let rel = crate::codebase::ts_source::relative_slash_path(root, path);
    let comments = Comments::new(source, program);
    let multiple = profiles.len() > 1;
    let mut functions = std::collections::BTreeMap::new();
    profiles
        .iter()
        .map(|options| {
            let head_calls_only = plan.embedded_sql_head_calls_only.contains(options);
            if !scopes.contains_key(options) {
                let mut scope = scoped_bindings::collect(program, options);
                scope.share_declared_types(scopes.values());
                scopes.insert(options.clone(), scope);
            }
            let mut facts = extract_with_scope_demand(
                path,
                program,
                source,
                options,
                SqlProjectionDemand {
                    file_queries: file_queries.map(|queries| &queries.reads),
                    functions: multiple.then(|| {
                        &*functions
                            .entry((
                                &options.trusted_sql_tags,
                                &options.raw_sql_tags,
                                head_calls_only,
                            ))
                            .or_default()
                    }),
                    head_calls_only,
                    exact_sql_origins: plan.postgres_grouping,
                    ratchet_member_sql: plan.baseline_ratchet,
                    ..Default::default()
                },
                scopes.get_mut(options).expect("scope was just collected"),
            );
            let scans = plan.embedded_sql_rule_ids.get(options).map(Vec::as_slice);
            assign_unproven_rules(&mut facts, scans, &rel, &comments);
            if let Some(trust) = &mut facts.pending_relative.export_trust {
                assign_unproven_rules(&mut trust.facts, scans, &rel, &comments);
            }
            (options.clone(), facts)
        })
        .collect()
}

fn assign_unproven_rules(
    facts: &mut crate::codebase::postgres::EmbeddedSqlFileFacts,
    scans: Option<&[crate::codebase::postgres::EmbeddedSqlRuleScan]>,
    rel: &str,
    comments: &Comments<'_, '_>,
) {
    let Some(scans) = scans else {
        crate::codebase::postgres::retain_unproven_spans(facts);
        return;
    };
    let mut ids = Vec::new();
    for scan in scans {
        if scan.paths.includes(rel) && !ids.contains(&scan.rule_id) {
            ids.push(scan.rule_id.clone());
        }
    }
    if ids.is_empty() {
        facts.unproven_member_queries.clear();
        facts.record_unproven_spans = false;
        return;
    }
    facts.postgres_rule_ids = ids;
    comments.mark_suppressed(facts);
    crate::codebase::postgres::retain_unproven_spans(facts);
}
