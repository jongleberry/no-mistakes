#[cfg(feature = "mermaid-validation")]
pub use no_mistakes_rules_quality::mermaid_validation::{
    validate_markdown, MermaidValidationDiagnostic, MermaidValidationDiagnosticCode,
    MermaidValidationResult,
};
