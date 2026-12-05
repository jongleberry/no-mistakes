use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub const RULE_ID: &str = "postgres-require-fk-on-delete";

pub fn evaluate(root: &Path, facts: &[&SqlSchemaFileFacts]) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for file in facts.iter().map(|file| file.ddl_facts()) {
        let rel = relative_slash_path(root, &file.path);
        for fk in &file.foreign_keys {
            if !missing_explicit_on_delete(fk.delete_action.as_deref()) {
                continue;
            }
            let column = fk
                .column_names
                .first()
                .map(String::as_str)
                .unwrap_or("foreign key");
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: fk.line.max(1),
                message: format!(
                    "{rel}:{}: foreign keys must declare an explicit ON DELETE action",
                    fk.line.max(1)
                ),
                import: None,
                target: Some(format!("{}.{}", fk.table_name, column)),
            });
        }
    }
    findings
}

fn missing_explicit_on_delete(action: Option<&str>) -> bool {
    matches!(action, None | Some("NO ACTION"))
}
