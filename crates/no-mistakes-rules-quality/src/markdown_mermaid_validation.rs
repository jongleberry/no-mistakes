#[cfg(feature = "mermaid-validation")]
use anyhow::Result;
#[cfg(feature = "mermaid-validation")]
use merman_analysis::Analyzer;
#[cfg(feature = "mermaid-validation")]
use rayon::prelude::*;
#[cfg(feature = "mermaid-validation")]
use std::path::{Path, PathBuf};

#[cfg(feature = "mermaid-validation")]
use crate::mermaid_validation::{
    validate_mermaid_fences, MermaidValidationDiagnostic, MermaidValidationDiagnosticCode,
};
#[cfg(feature = "mermaid-validation")]
use no_mistakes_rule_kernel::finding::RuleFinding;

pub const RULE_ID: &str = "markdown-mermaid-validation";

#[cfg(not(feature = "mermaid-validation"))]
pub fn feature_disabled_message() -> &'static str {
    "markdown-mermaid-validation requires the default mermaid-validation Cargo feature; this feature gate lets core and benchmark builds exclude the merman-analysis dependency; rebuild without --no-default-features or enable --features mermaid-validation"
}

#[cfg(all(test, not(feature = "mermaid-validation")))]
mod feature_disabled_tests {
    #[test]
    fn message_explains_the_feature_boundary_and_fix() {
        let message = super::feature_disabled_message();
        assert!(message.contains("core and benchmark builds"));
        assert!(message.contains("exclude the merman-analysis dependency"));
        assert!(message.contains("--features mermaid-validation"));
    }
}

#[cfg(feature = "mermaid-validation")]
fn findings_for_path(
    root: &Path,
    path: &Path,
    facts: &super::markdown_facts::MarkdownFactMap,
    analyzer: &Analyzer,
) -> Result<Vec<RuleFinding>> {
    let markdown = facts.get_for_rule(path, RULE_ID)?;
    let file = super::markdown_scope::finding_key(root, path);
    Ok(
        validate_mermaid_fences(analyzer, &markdown.mermaid_fences, &file)
            .diagnostics
            .into_iter()
            .map(finding)
            .collect(),
    )
}

#[cfg(feature = "mermaid-validation")]
fn finding(diagnostic: MermaidValidationDiagnostic) -> RuleFinding {
    let message = match diagnostic.code {
        MermaidValidationDiagnosticCode::InvalidSyntax => {
            let diagram_type = diagnostic
                .diagram_type
                .as_deref()
                .map(|kind| format!(" ({kind})"))
                .unwrap_or_default();
            let location = match (diagnostic.diagram_line, diagnostic.diagram_column) {
                (Some(line), Some(column)) => format!(" at diagram line {line}, column {column}"),
                (Some(line), None) => format!(" at diagram line {line}"),
                _ => String::new(),
            };
            format!(
                "invalid Mermaid diagram{diagram_type}{location}: {}",
                diagnostic.message
            )
        }
        MermaidValidationDiagnosticCode::UnclosedFence => diagnostic.message,
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: diagnostic.file,
        line: diagnostic.fence_line,
        message,
        import: None,
        target: None,
    }
}

#[cfg(feature = "mermaid-validation")]
pub fn scan(
    root: &Path,
    targets: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
    analyzer: &Analyzer,
) -> Result<Vec<RuleFinding>> {
    let findings = targets
        .par_iter()
        .map(|path| findings_for_path(root, path, facts, analyzer))
        .collect::<Result<Vec<_>>>()?;
    Ok(findings.into_iter().flatten().collect())
}
#[cfg(all(test, feature = "mermaid-validation"))]
mod tests;
