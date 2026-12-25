//! The `sqlRelations` facts of one file, read from the program the request
//! already parsed.
use super::{TsFactContext, TsFactPlan};
use no_mistakes_postgres_engine::template_relations::{
    template_relations_with_options, ParseFailure, TemplateRelationFacts, TemplateRelationOptions,
};
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Each file with the distinct tag and executor option sets naming it.
pub type SqlRelationTargets = BTreeMap<PathBuf, Vec<TemplateRelationOptions>>;

/// What one file says under one option set.
#[derive(Debug, Clone)]
pub(crate) struct SqlRelationFact {
    pub(crate) target: TemplateRelationOptions,
    pub(crate) facts: TemplateRelationFacts,
}

/// The facts of one file, when a `sqlRelations` query names it. `source` is
/// the text the recovered `program` of this thread's callback was parsed from.
pub(crate) fn for_plan(
    plan: TsFactPlan,
    context: &TsFactContext,
    path: &Path,
    program: &Program<'_>,
    source: &str,
    parse_error: Option<&str>,
) -> Option<Arc<Vec<SqlRelationFact>>> {
    let wanted = context.sql_relation_targets.get(path)?;
    if !plan.sql_relations {
        return None;
    }
    no_mistakes_ts_facts::hooks::record_work("ts_facts.sql_relation_files", 1);
    let failure = parse_error.map(|_| ParseFailure {
        offset: no_mistakes_ts_facts::ast::current_diagnostic_offset(),
    });
    let facts = wanted.iter().map(|target| SqlRelationFact {
        target: target.clone(),
        facts: template_relations_with_options(path, program, source, target, failure),
    });
    Some(Arc::new(facts.collect()))
}

/// Combine the per-file targets of the file queries of two contexts.
pub(crate) fn merge_targets(
    into: &mut TsFactContext,
    static_call_files: &BTreeSet<PathBuf>,
    sql_relation_targets: &SqlRelationTargets,
) {
    if !static_call_files.is_empty() {
        Arc::make_mut(&mut into.static_call_files).extend(static_call_files.iter().cloned());
    }
    if sql_relation_targets.is_empty() {
        return;
    }
    let targets = Arc::make_mut(&mut into.sql_relation_targets);
    for (path, target_lists) in sql_relation_targets {
        for target in target_lists {
            add_target(targets, path, target);
        }
    }
}

/// Record that one request reads `path` with `target`.
pub fn add_target(
    targets: &mut SqlRelationTargets,
    path: &Path,
    target: &TemplateRelationOptions,
) {
    let lists = targets.entry(path.to_path_buf()).or_default();
    if !lists.iter().any(|list| list == target) {
        lists.push(target.clone());
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
