//! The published library links the core engine with all rule implementations.

pub use no_mistakes_core::*;
pub use registration::dynamodb::api as dynamodb_api;

#[cfg(feature = "mermaid-validation")]
pub mod mermaid_validation {
    pub use no_mistakes_rules_quality::mermaid_validation::{
        validate_markdown, MermaidValidationDiagnostic, MermaidValidationDiagnosticCode,
        MermaidValidationResult,
    };
}

mod registration;
