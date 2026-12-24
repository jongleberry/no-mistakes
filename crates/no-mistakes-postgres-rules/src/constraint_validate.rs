use crate::migration_history::{diagnosed, same_migration, Fate, HistoryCache, HistoryGap};
use no_mistakes_postgres_sql::{SqlNamedConstraint, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod history;
use history::{declared, grouped, live, validates_renamed, Declared};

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
    let adds_by_key = grouped(&adds, |add| key(add.constraint));
    let checks_by_key = grouped(&validates, |validate| key(validate.constraint));
    let lines = grouped(&adds, |add| (&add.file, add.constraint.line));
    for add in &adds {
        let Declared {
            file, constraint, ..
        } = add;
        let object = key(constraint);
        let siblings = &lines[&(file, constraint.line)];
        // A deployed database never runs a validate that only undoes a migration.
        let checks: Vec<_> = checks_by_key
            .get(&object)
            .into_iter()
            .flatten()
            .copied()
            .filter(|validate| add.rollback || !validate.rollback)
            .collect();
        if checks.is_empty() {
            // A validate after a rename has another written name.
            let settled = match live(&history, siblings, add) {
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
        let (relation, record) = match live(&history, siblings, add) {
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
        let put_back = checks
            .iter()
            .any(|validate| validate.order < add.order && same_migration(&validate.file, file));
        let written = (constraint.table_name.as_str(), constraint.name.as_str());
        let lost = record.is_some_and(|it| history.lost_validation(&it, written));
        if proven && !put_back && lost {
            missing(&mut findings, add, object);
            continue;
        }
        let (Some((first_add, last_add)), Some((_, last_check))) =
            (ends(&adds_by_key[&object]), ends(&checks))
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
        if adds_by_key.contains_key(&key(constraint))
            || validates_renamed(&history, &adds, constraint)
        {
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
type Place = ((Option<usize>, usize), String);

/// The first and the last of these statements that a deployment runs.
fn ends(of: &[&Declared<'_>]) -> Option<(Place, Place)> {
    let mut places: Vec<_> = of
        .iter()
        .filter(|declared| !declared.rollback)
        .map(|declared| (declared.order, declared.file.clone()))
        .collect();
    places.sort();
    places.first().cloned().zip(places.last().cloned())
}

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
