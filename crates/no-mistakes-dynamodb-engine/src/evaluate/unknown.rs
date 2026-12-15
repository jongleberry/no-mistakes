use super::{options::table_covered, DynamodbAccessSafetyOptions, DynamodbEvaluationOutput};
use crate::facts::{DynamoOpKind as Op, DynamoOperationFact};
use crate::schema::DynamoSchema;
use no_mistakes_rule_kernel::{file_diagnostics::Unanalyzable, finding::RuleFinding};

pub(super) fn check(
    rule: &str,
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
    output: &mut DynamodbEvaluationOutput,
) {
    let Some(field) = unresolved(fact, schema, options) else {
        return;
    };
    let destination = match options.unanalyzable.unwrap_or(Unanalyzable::Advise) {
        Unanalyzable::Ignore => return,
        Unanalyzable::Advise => &mut output.advisories,
        Unanalyzable::Report | Unanalyzable::Error => &mut output.findings,
    };
    destination.push(RuleFinding {
        rule: rule.to_owned(),
        file: fact.file.clone(),
        line: fact.line,
        message: format!("Cannot verify DynamoDB safety because {field} is dynamic. Use a statically traceable command and input."),
        import: None,
        target: Some("unanalyzable".to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    });
}

fn unresolved(
    fact: &DynamoOperationFact,
    schema: Option<&DynamoSchema>,
    options: &DynamodbAccessSafetyOptions,
) -> Option<&'static str> {
    let op = fact.operation;
    if op == Op::Unknown {
        return Some("the command");
    }
    if fact.in_loop && fact.unprocessed == crate::facts::DynamoBatchUnprocessedState::Unknown {
        return Some("the retry subset");
    }
    let tenant = options.tenant_key.as_ref().filter(|_| op.is_single_keyed());
    let ttl = options.ttl.as_ref().filter(|_| op == Op::PutItem);
    let schema = schema.filter(|s| {
        !s.tables.is_empty()
            && (op.is_single_keyed()
                || matches!(
                    op,
                    Op::Query | Op::Scan | Op::PaginateQuery | Op::PaginateScan
                ))
    });
    let Some(table) = fact.table.known() else {
        return (tenant.is_some() || ttl.is_some() || schema.is_some()).then_some("TableName");
    };
    if fact.written_attributes.known().is_none()
        && (tenant.is_some_and(|p| table_covered(table, &p.tables, &p.exclude_tables))
            || ttl.is_some_and(|p| table_covered(table, &p.tables, &p.exclude_tables)))
    {
        return Some("the item or key");
    }
    schema?.tables.get(table)?;
    if fact.index_name_uncertain || (fact.index_name_specified && fact.index_name.known().is_none())
    {
        return Some("IndexName");
    }
    (matches!(op, Op::Query | Op::PaginateQuery) && fact.key_condition_expression.known().is_none())
        .then_some("KeyConditionExpression")
}
