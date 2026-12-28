mod declared;
mod evaluate;
pub mod lexical_policy;

use lexical_policy::{Kind, Reader, Value};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use no_mistakes_testing_engine::ids::VITEST_PROJECT_POLICY as RULE_ID;
pub use no_mistakes_testing_engine::vitest_project_policy::{
    Declared, IncompleteFailure, LiteralKind, Options, Parity, PolicyDiagnostics,
};

pub trait PolicySourceParser {
    fn read_lossy(&self, path: &Path) -> Option<Arc<str>>;
    fn read_strict(&self, path: &Path) -> Option<Arc<str>>;
    fn with_parsed_program<R>(
        &self,
        path: &Path,
        source: Arc<str>,
        f: impl FnOnce(&Program<'_>, &str) -> R,
    ) -> Option<R>;
}

pub fn evaluate_application<P: PolicySourceParser>(
    root: &Path,
    options: &Options,
    config_path: &Path,
    allowed: BTreeSet<PathBuf>,
    declaration_paths: &[PathBuf],
    parser: &P,
) -> PolicyDiagnostics {
    let mut application = PolicyDiagnostics::default();
    if options.check_effective() {
        let mut reader = Reader::new(parser, allowed.clone());
        application = evaluate::check(root, options, reader.read(config_path), &allowed);
    }
    let declarations = declared::check(root, &options.declared, declaration_paths, parser);
    application.findings.extend(declarations.findings);
    application.incomplete.extend(declarations.incomplete);
    application
}

fn finding(root: &Path, value: &Value, project: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: relative_slash_path(root, &value.file),
        line: value.line,
        message: format!(
            "Vitest project {project}: {message}; declare literal test properties to keep project policy statically verifiable"
        ),
        import: None,
        target: None,
        uncovered_lines: Vec::new(),
    }
}

fn exclude_finding(root: &Path, value: &Value, project: &str, missing: &[String]) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: relative_slash_path(root, &value.file),
        line: value.line,
        message: format!(
            "Vitest project {project}: add {} to test.exclude",
            missing.join(", ")
        ),
        import: None,
        target: None,
    }
}

fn incomplete(root: &Path, value: &Value, property: &str, project: &str) -> IncompleteFailure {
    IncompleteFailure {
        consumer: RULE_ID.into(),
        file: Some(PathBuf::from(relative_slash_path(root, &value.file))),
        property: Some(property.into()),
        message: format!(
            "Vitest project {project} is incomplete: {property} is not statically known; replace dynamic configuration with literal properties in the config or declared helpers"
        ),
    }
}
