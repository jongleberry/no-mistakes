//! Migration statements that leave a foreign key index or a constraint validation undecided.
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::{postgres_constraint_validate, postgres_fk_index};
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_postgres_rules::{constraint_validate, fk_index};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn gaps(
    root: &Path,
    rule: &RuleDef,
    paths: &[PathBuf],
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    if ![
        postgres_fk_index::RULE_ID,
        postgres_constraint_validate::RULE_ID,
    ]
    .contains(&rule.rule.as_str())
    {
        return Ok(Vec::new());
    }
    let files = paths
        .iter()
        .map(|path| facts.postgres_schema_file(path))
        .collect::<Result<Vec<_>>>()?;
    let (gaps, claim) = if rule.rule == postgres_fk_index::RULE_ID {
        let options = fk_index::compile_options(&rule.try_rule_options()?);
        let gaps = fk_index::history_gaps(root, &files, &options.eval, facts.migration_histories());
        (gaps, "still has a leading btree/hash index; create the replacement index, run the statement unconditionally, or suppress this diagnostic with a reason")
    } else {
        let gaps = constraint_validate::history_gaps(root, &files, facts.migration_histories());
        (gaps, "is validated; run a VALIDATE CONSTRAINT after it unconditionally, or suppress this diagnostic with a reason")
    };
    // One unproven statement can leave many objects in doubt. It is still one diagnostic.
    let mut statements = BTreeMap::<_, Vec<_>>::new();
    for gap in gaps {
        let objects = statements.entry((gap.file, gap.line)).or_default();
        objects.push(gap.object);
    }
    Ok(statements
        .into_iter()
        .map(|((file, line), objects)| {
            let object = match objects.as_slice() {
                [object] => format!("`{object}`"),
                [object, others @ ..] => format!("`{object}` (and {} more)", others.len()),
                [] => String::new(),
            };
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: rule.rule.clone(),
                message: format!("cannot prove after this statement that {object} {claim}"),
                file,
                line,
                import: None,
                target: Some("unanalyzable".to_owned()),
            }
        })
        .collect())
}
