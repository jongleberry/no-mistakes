use super::{render, shell_quote, RenderFormat};
use crate::types::{empty_result, CheckCommand, CheckKind, ImpactedChecksReport, WarningRecord};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct RenderWarning {
    r#type: String,
    message: String,
    file: String,
}

impl WarningRecord for RenderWarning {
    fn warning_type(&self) -> &str {
        &self.r#type
    }

    fn file(&self) -> &str {
        &self.file
    }

    fn message(&self) -> &str {
        &self.message
    }
}

#[test]
fn shell_quote_escapes_unsafe_tokens() {
    assert_eq!(shell_quote("vitest"), "vitest");
    assert_eq!(shell_quote("src/a b.ts"), "'src/a b.ts'");
    assert_eq!(shell_quote("it's"), "'it'\\''s'");
    assert_eq!(shell_quote(""), "''");
}

#[test]
fn renders_empty_warnings_and_fallback() {
    let report = ImpactedChecksReport {
        changed_files: Vec::new(),
        checks: Vec::new(),
        warnings: vec![RenderWarning {
            r#type: "dynamic-import".to_string(),
            message: "uncertain".to_string(),
            file: "a.ts".to_string(),
        }],
        fallback_triggered: true,
        empty_result: None,
    };
    let human = render(&report, RenderFormat::Human).unwrap();
    assert!(human.contains("No checks for the changed files"));
    assert!(human.contains("warning: a.ts: uncertain"));
    assert!(human.contains("fallback triggered"));
}

#[test]
fn renders_every_format_and_empty_classification() {
    let report: ImpactedChecksReport<RenderWarning> = ImpactedChecksReport {
        changed_files: vec!["src/foo.ts".into()],
        checks: vec![CheckCommand {
            name: "eslint".into(),
            kind: CheckKind::Generic,
            command: vec![
                "pnpm".into(),
                "exec".into(),
                "eslint".into(),
                "a b.ts".into(),
            ],
            files: vec!["a b.ts".into()],
        }],
        warnings: Vec::new(),
        fallback_triggered: false,
        empty_result: None,
    };
    assert!(empty_result(&report).is_none());
    assert!(render(&report, RenderFormat::Json)
        .unwrap()
        .contains("\"checks\""));
    assert!(render(&report, RenderFormat::Yml)
        .unwrap()
        .contains("checks:"));
    assert_eq!(
        render(&report, RenderFormat::Paths).unwrap(),
        "pnpm exec eslint 'a b.ts'\n"
    );
    assert!(render(&report, RenderFormat::Md)
        .unwrap()
        .contains("- pnpm exec"));
    assert!(render(&report, RenderFormat::Human)
        .unwrap()
        .contains("pnpm exec"));

    let mut empty: ImpactedChecksReport<RenderWarning> = ImpactedChecksReport {
        changed_files: Vec::new(),
        checks: Vec::new(),
        warnings: Vec::new(),
        fallback_triggered: false,
        empty_result: None,
    };
    empty.empty_result = empty_result(&empty);
    assert_eq!(
        empty.empty_result.as_ref().map(|item| item.code.as_str()),
        Some("no-changed-files")
    );
    assert!(render(&empty, RenderFormat::Paths).unwrap().is_empty());
    assert!(render(&empty, RenderFormat::Json)
        .unwrap()
        .contains("empty_result"));
}
