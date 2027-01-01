use super::CheckFactPlan;
use crate::postgres::{sql_identifier_syntax, EmbeddedSqlOptions};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use oxc_ast::ast::Program;
use std::path::Path;

#[cfg(test)]
mod tests;

fn profiles(root: &Path, path: &Path, plan: &CheckFactPlan) -> Vec<EmbeddedSqlOptions> {
    plan.sql_identifier_profiles
        .iter()
        .filter(|(_, scans)| scans.iter().any(|scan| scan.includes(root, path)))
        .map(|(profile, _)| profile.clone())
        .collect()
}
/// Return only the configured typed-executor identities whose low-effort scan
/// selects this file, grouped by the exact embedded-SQL profile they support.
pub(super) fn typed_executor_types_by_profile(
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
) -> Vec<(
    EmbeddedSqlOptions,
    Vec<no_mistakes_core::config::v2::schema::EffectTargetConfig>,
)> {
    plan.sql_identifier_profiles
        .iter()
        .filter_map(|(profile, scans)| {
            let mut types = scans
                .iter()
                .filter(|scan| scan.includes(root, path))
                .flat_map(|scan| scan.typed_executor_types().iter().cloned())
                .collect::<Vec<_>>();
            if types.is_empty() {
                return None;
            }
            types.sort_by(|left, right| {
                (&left.module, &left.export).cmp(&(&right.module, &right.export))
            });
            types
                .dedup_by(|left, right| left.module == right.module && left.export == right.export);
            Some((profile.clone(), types))
        })
        .collect()
}
pub(super) fn declared_factories_by_profile(
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
) -> Vec<(
    EmbeddedSqlOptions,
    Vec<no_mistakes_core::config::v2::schema::EffectTargetConfig>,
)> {
    plan.sql_identifier_profiles
        .iter()
        .filter_map(|(profile, scans)| {
            let mut factories = scans
                .iter()
                .filter(|scan| scan.includes(root, path))
                .flat_map(|scan| scan.declared_factories().iter().cloned())
                .collect::<Vec<_>>();
            if factories.is_empty() {
                return None;
            }
            factories.sort_by(|left, right| {
                (&left.module, &left.export).cmp(&(&right.module, &right.export))
            });
            factories
                .dedup_by(|left, right| left.module == right.module && left.export == right.export);
            Some((profile.clone(), factories))
        })
        .collect()
}
pub(super) fn collect_with_scopes(
    root: &Path,
    path: &Path,
    source: &str,
    program: &Program<'_>,
    ts: &TsFileFacts,
    plan: &CheckFactPlan,
    scopes: &mut crate::postgres::embedded::scoped_bindings::PreparedScopes,
) -> Option<sql_identifier_syntax::FileFacts> {
    let profiles = profiles(root, path, plan);
    if profiles.is_empty() {
        return no_mistakes_core::codebase::postgres_analysis::identifier_plan::member_evidence(
            plan,
        )
        .then(|| sql_identifier_syntax::provider_literals(program))
        .filter(|facts| !facts.member_literals.is_empty());
    }
    let typed = typed_executor_types_by_profile(root, path, plan)
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let factories = declared_factories_by_profile(root, path, plan)
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut facts = sql_identifier_syntax::collect_with_scopes(
        program,
        ts,
        source,
        &profiles,
        (&typed, &factories),
        scopes,
        plan.baseline_ratchet,
    );
    register(root, path, plan, &mut facts);
    Some(facts)
}
pub(super) fn invalid(
    root: &Path,
    path: &Path,
    source: &str,
    program: &Program<'_>,
    plan: &CheckFactPlan,
) -> sql_identifier_syntax::FileFacts {
    let mut facts =
        sql_identifier_syntax::collect_invalid(program, source, &profiles(root, path, plan));
    register(root, path, plan, &mut facts);
    facts
}
fn register(
    root: &Path,
    path: &Path,
    plan: &CheckFactPlan,
    facts: &mut sql_identifier_syntax::FileFacts,
) {
    facts.low_applications =
        no_mistakes_core::codebase::check_facts::sql_source_prerequisites::planned_low_applications(
            root, path, plan,
        );
}
pub(crate) fn policy_selected(root: &Path, path: &Path, plan: &CheckFactPlan) -> bool {
    plan.sql_identifier_profiles.values().any(|scans| {
        scans.iter().any(|scan| {
            sql_identifier_syntax::statement_policy::supports(&scan.rule)
                && scan.includes(root, path)
        })
    })
}
