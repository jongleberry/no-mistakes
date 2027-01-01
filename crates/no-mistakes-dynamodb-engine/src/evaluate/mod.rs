mod blocking;
pub mod options;
mod policies;
mod tx_duplicates;
mod unresolved;
mod warnings;

use crate::facts::DynamoFileFacts;
use crate::schema::DynamoSchema;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{
    DynamoScanAllowEntry, DynamoTenantKeyPolicy, DynamoTtlPolicy, DynamoWarningPolicy,
    DynamodbAccessSafetyOptions,
};
use std::collections::BTreeSet;

/// Output of evaluating static DynamoDB facts against safety options.
#[derive(Debug, Default)]
pub struct DynamodbEvaluationOutput {
    pub unanalyzable: Vec<RuleFinding>,
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
    pub used_allow_indices: BTreeSet<usize>,
}

/// Evaluate extracted DynamoDB facts across files.
pub fn evaluate_facts(
    rule_id: &str,
    files: &[DynamoFileFacts],
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
) -> Result<DynamodbEvaluationOutput> {
    evaluate_fact_refs(rule_id, files, schema, options)
}

/// Evaluate request-owned projections without cloning operations for each application.
pub fn evaluate_fact_refs<'a>(
    rule_id: &str,
    files: impl IntoIterator<Item = &'a DynamoFileFacts>,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
) -> Result<DynamodbEvaluationOutput> {
    options.validate()?;
    let allow_globs = options.compile_allow_globs()?;
    let mut output = DynamodbEvaluationOutput::default();

    for file in files {
        if !options.allows_language(file.language) {
            continue;
        }
        let mut unresolved = |line, input: &str| {
            output.unanalyzable.push(RuleFinding {
                rule: rule_id.to_owned(),
                file: file.file.clone(),
                line,
                message: format!("Cannot verify {rule_id}: unresolved {input}. Use explicit SDK bindings and statically known inputs."),
                import: None,
                target: Some("unanalyzable".to_owned()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            });
        };
        for &line in &file.unresolved_send_lines {
            unresolved(line, "DynamoDB send receiver or command");
        }
        for fact in &file.operations {
            if fact.ambiguous_pagination_response {
                unresolved(
                    fact.line,
                    if fact.judged_at_definition {
                        "pagination through a local helper. Return LastEvaluatedKey with Items from the caller to expose the continuation"
                    } else {
                        "response supplying DynamoDB Items and LastEvaluatedKey"
                    },
                );
            }
            if unresolved::unresolved_gsi_consistency(fact, schema) {
                unresolved(fact.line, "ConsistentRead on a Global Secondary Index");
            }
            if let Some(input) = unresolved::unresolved_input(fact, schema, options) {
                unresolved(fact.line, input);
            }
            blocking::check_blocking(
                rule_id,
                fact,
                schema,
                options,
                &allow_globs,
                &mut output.used_allow_indices,
                &mut output.findings,
            );
            match options.warnings {
                DynamoWarningPolicy::Advise => {
                    warnings::check_warnings(
                        rule_id,
                        fact,
                        schema,
                        options,
                        &mut output.advisories,
                    );
                }
                DynamoWarningPolicy::Report => {
                    warnings::check_warnings(rule_id, fact, schema, options, &mut output.findings);
                }
                DynamoWarningPolicy::Ignore => {}
            }
        }
    }

    output.unanalyzable.sort();
    output.unanalyzable.dedup();
    output.findings.sort();
    output.findings.dedup();
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}
