use crate::migration_history::{diagnosed, same_migration, Fate, HistoryCache, HistoryGap};
use no_mistakes_postgres_sql::{SqlNamedConstraint, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod history;
use history::{declared, live, validates_renamed, Declared};

pub const RULE_ID: &str = "postgres-constraint-validate";

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    cache: &HistoryCache,
) -> Vec<RuleFinding> {
    judge(root, facts, cache).0
}

/// Statements that leave the validation of a constraint undecided.
pub fn history_gaps(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    cache: &HistoryCache,
) -> BTreeSet<HistoryGap> {
    judge(root, facts, cache).1
}

fn judge(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    cache: &HistoryCache,
) -> (Vec<RuleFinding>, BTreeSet<HistoryGap>) {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let adds = declared(root, &facts, |file| &file.not_valid_constraints);
    let validates = declared(root, &facts, |file| &file.validated_constraints);
    let mut findings = BTreeMap::new();
    let mut gaps = BTreeSet::new();
    if adds.is_empty() && validates.is_empty() {
        return (Vec::new(), gaps);
    }
    let history = cache.replay(root, &facts);
    let diagnosed = diagnosed(root, &facts);
    let key = |constraint: &SqlNamedConstraint| {
        format!(
            "{}.{}",
            history.table_key(&constraint.table_name),
            constraint.name
        )
    };
    let checked_keys: BTreeSet<_> = validates
        .iter()
        .map(|validate| key(validate.constraint))
        .collect();
    let added: BTreeSet<_> = adds.iter().map(|add| key(add.constraint)).collect();
    let last = |of: &[Declared<'_>], wanted: &str| {
        of.iter()
            .filter(|declared| key(declared.constraint) == wanted)
            .map(|declared| (declared.order, declared.file.clone()))
            .max()
    };
    for add in &adds {
        let Declared {
            file, constraint, ..
        } = add;
        let paired = checked_keys.contains(&key(constraint));
        // A migration that validates and then adds again may add in its rollback.
        let rolled_back = validates.iter().any(|validate| {
            validate.order < add.order
                && same_migration(&validate.file, file)
                && key(validate.constraint) == key(constraint)
        });
        let missing = match live(&history, &adds, add) {
            Fate::Removed | Fate::Live((_, true)) => false,
            Fate::Live((relation, false))
                if relation.coverage.constraints.is_proven() && !rolled_back =>
            {
                true
            }
            fate if paired => {
                let object = key(constraint);
                let added = last(&adds, &object);
                let last_check = last(&validates, &object);
                // Otherwise the validate after the add may not run.
                let unvalidated = last_check < added;
                if unvalidated || matches!(fate, Fate::Live(_)) {
                    let statement = if unvalidated { added } else { last_check };
                    gaps.extend(statement.map(|((_, line), file)| HistoryGap {
                        file,
                        line,
                        object,
                    }));
                }
                false
            }
            Fate::Live(_) | Fate::Unknown => true,
        };
        if missing {
            findings.entry((false, key(constraint))).or_insert_with(|| {
                let name = &constraint.name;
                finding(file, constraint, format!(
                    "ALTER TABLE ADD CONSTRAINT {name} NOT VALID must have a matching VALIDATE CONSTRAINT"
                ))
            });
        }
    }
    for Declared {
        file, constraint, ..
    } in &validates
    {
        if added.contains(&key(constraint)) || validates_renamed(&history, &adds, constraint) {
            continue;
        }
        findings.entry((true, key(constraint))).or_insert_with(|| {
            let name = &constraint.name;
            finding(
                file,
                constraint,
                format!("VALIDATE CONSTRAINT {name} has no matching named NOT VALID add"),
            )
        });
    }
    gaps.retain(|gap| !diagnosed.contains(&(gap.file.clone(), gap.line)));
    (findings.into_values().collect(), gaps)
}

fn finding(file: &str, constraint: &SqlNamedConstraint, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: constraint.line.max(1),
        message,
        import: None,
        target: Some(format!("{}.{}", constraint.table_name, constraint.name)),
    }
}
