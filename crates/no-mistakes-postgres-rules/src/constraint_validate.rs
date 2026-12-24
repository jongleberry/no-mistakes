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
    let mut findings = Findings::new();
    let mut gaps = BTreeSet::new();
    if facts
        .iter()
        .all(|file| file.not_valid_constraints.is_empty() && file.validated_constraints.is_empty())
    {
        return (Vec::new(), gaps);
    }
    let history = cache.replay(root, &facts);
    let adds = declared(root, &history, &facts, |file| &file.not_valid_constraints);
    let validates = declared(root, &history, &facts, |file| &file.validated_constraints);
    let diagnosed = diagnosed(root, &facts);
    let key = |constraint: &SqlNamedConstraint| {
        format!(
            "{}.{}",
            history.table_key(&constraint.table_name),
            constraint.name
        )
    };
    let added: BTreeSet<_> = adds.iter().map(|add| key(add.constraint)).collect();
    // The first and the last statement about one constraint that a deployment runs.
    let ends = |of: &[Declared<'_>], wanted: &str| {
        let mut places: Vec<_> = of
            .iter()
            .filter(|declared| !declared.rollback && key(declared.constraint) == wanted)
            .map(|declared| (declared.order, declared.file.clone()))
            .collect();
        places.sort();
        places.first().cloned().zip(places.last().cloned())
    };
    for add in &adds {
        let Declared {
            file, constraint, ..
        } = add;
        let object = key(constraint);
        let is_checked = |validate: &Declared<'_>| key(validate.constraint) == object;
        if !validates.iter().any(is_checked) {
            // A validate after a rename has another written name.
            let settled = match live(&history, &adds, add) {
                Fate::Removed => true,
                Fate::Live(_, record) => record.validated,
                Fate::Unknown => false,
            };
            if !settled {
                missing(&mut findings, add, object);
            }
            continue;
        }
        if add.rollback {
            continue;
        }
        let (relation, record) = match live(&history, &adds, add) {
            Fate::Removed => continue,
            Fate::Live(_, record) if record.validated => continue,
            Fate::Live(relation, record) => (Some(relation), Some(record)),
            Fate::Unknown => (None, None),
        };
        // An uncertain statement may name the constraint as it was before a rename.
        let proven = relation.zip(record).is_some_and(|(relation, record)| {
            [&constraint.name, record.name]
                .iter()
                .all(|name| history.constraint_is_proven(relation, name))
        });
        // A migration that validates and then adds again may add in its rollback.
        let put_back = validates.iter().any(|validate| {
            validate.order < add.order
                && same_migration(&validate.file, file)
                && is_checked(validate)
        });
        let written = (constraint.table_name.as_str(), constraint.name.as_str());
        let lost = record.is_some_and(|it| history.lost_validation(&it, written));
        if proven && !put_back && lost {
            missing(&mut findings, add, object);
            continue;
        }
        let (Some((first_add, last_add)), Some((_, last_check))) =
            (ends(&adds, &object), ends(&validates, &object))
        else {
            continue;
        };
        // A validate before the only add says nothing about the order in which they run.
        let unproven = if first_add < last_check && last_check < last_add {
            last_add
        } else if relation.is_some() && !proven && last_add < last_check {
            // It may not run.
            last_check
        } else {
            continue;
        };
        let ((_, line), file) = unproven;
        gaps.insert(HistoryGap { file, line, object });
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

type Findings = BTreeMap<(bool, String), RuleFinding>;

fn missing(findings: &mut Findings, add: &Declared<'_>, object: String) {
    let name = &add.constraint.name;
    findings.entry((false, object)).or_insert_with(|| {
        finding(
            &add.file,
            add.constraint,
            format!("ALTER TABLE ADD CONSTRAINT {name} NOT VALID must have a matching VALIDATE CONSTRAINT"),
        )
    });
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
