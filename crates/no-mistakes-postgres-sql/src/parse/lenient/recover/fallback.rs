use super::bodies::recover_chr_encoded;
use super::partition::recover_partition_change;
use super::{failure, queries, schema, LocatedStatement};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn recover_unparsed(
    chunk: &[Token],
    original: Option<&[TokenWithSpan]>,
    allow_concurrent_detach: bool,
    handled_procedural: &mut Option<bool>,
    procedural_body: bool,
) -> Vec<LocatedStatement> {
    if let Some(tokens) = original {
        if let Some((statement, functions, arbiter)) = crate::source::recover_conflict_calls(tokens)
        {
            let mut located = LocatedStatement::plain(statement);
            located.complete = true;
            located.recovered_functions = functions;
            located.policy_arbiter = arbiter;
            return vec![located];
        }
    }
    if let Some((partition_change, named)) =
        recover_partition_change(chunk, original, allow_concurrent_detach)
    {
        let mut located = LocatedStatement::plain(partition_change);
        located.partition_complete = named;
        return vec![located];
    }
    let recovered = recover_chr_encoded(chunk, original, allow_concurrent_detach);
    if !recovered.is_empty() {
        return recovered;
    }
    let failed = procedural_body && queries::loop_action_start(chunk).is_err();
    let expressions = queries::recover(chunk, original, procedural_body);
    let action_projected = expressions.iter().any(|(_, synthetic)| !synthetic);
    // Preserve guarded DML/DDL recovery alongside the condition.
    let mut projected: Vec<_> = expressions
        .into_iter()
        .map(|(statement, synthetic)| LocatedStatement::functions(statement, synthetic))
        .collect();
    let schema = schema::recover(chunk, original, allow_concurrent_detach, procedural_body);
    let has_schema = schema.is_some();
    *handled_procedural = (failed && has_schema).then_some(false);
    if schema.as_ref().is_some_and(|item| item.complete) {
        // The complete utility also validated its IF/ELSIF guard;
        // its synthetic condition is not partial statement recovery.
        for item in &mut projected {
            item.complete = true;
        }
    }
    projected.extend(schema);
    if !has_schema && !action_projected {
        projected.extend(failure::guarded_action(chunk, original));
    }
    projected
}
