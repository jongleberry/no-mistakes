use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub const RULE_ID: &str = "postgres-require-named-constraints";

pub fn evaluate(root: &Path, facts: &[&SqlSchemaFileFacts]) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for file in facts.iter().map(|file| file.ddl_facts()) {
        let rel = relative_slash_path(root, &file.path);
        for constraint in &file.unnamed_constraints {
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: constraint.line.max(1),
                message: format!(
                    "{rel}:{}: ALTER TABLE ADD {} constraints must have an explicit name for validation pairing",
                    constraint.line.max(1),
                    constraint.kind
                ),
                import: None,
                target: Some(format!("{}.{}", constraint.table_name, constraint.kind)),
            });
        }
    }
    findings
}
