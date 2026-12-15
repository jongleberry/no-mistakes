use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

mod compile;
pub use compile::{compile_options, Options};

pub const RULE_ID: &str = "postgres-identifier-length";

pub fn evaluate(root: &Path, facts: &[&SqlSchemaFileFacts], max_bytes: usize) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for file in facts.iter().map(|file| file.ddl_facts()) {
        let rel = relative_slash_path(root, &file.path);
        for identifier in &file.declared_identifiers {
            if identifier.name.len() <= max_bytes {
                continue;
            }
            findings.push(finding(&rel, identifier.line, &identifier.name, max_bytes));
        }
    }
    findings
}

fn finding(file: &str, line: usize, name: &str, max_bytes: usize) -> RuleFinding {
    let line = line.max(1);
    let explanation = if max_bytes == 63 {
        format!(
            "PostgreSQL truncates identifiers longer than 63 bytes to \"{}\"",
            truncate_identifier(name, 63)
        )
    } else {
        format!(
            "exceeds configured maxBytes {max_bytes}; shorten the declared name to at most {max_bytes} bytes"
        )
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: identifier \"{name}\" is {} bytes; {explanation}",
            name.len()
        ),
        import: None,
        target: Some(name.to_string()),
    }
}

pub fn truncate_identifier(name: &str, max_bytes: usize) -> String {
    if name.len() <= max_bytes {
        return name.to_string();
    }
    let mut end = max_bytes.min(name.len());
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_string()
}
