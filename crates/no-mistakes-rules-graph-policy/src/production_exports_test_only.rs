pub(crate) mod config;
mod extends;
mod native;
mod nextjs;
mod prerequisites;
mod runtime_reachability;
mod script_entries;
mod selector_advisories;
mod selector_gaps;
mod test_loads;
mod traversal;
mod used_in_file;

use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup, UnreadGlob};
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::codebase::ts_symbols::{ExportKind, FileSymbols};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::Path;

pub const RULE_ID: &str = "production-exports-only-used-by-tests";

const RUNTIME_RESOLVED_IMPORT_ADVICE: &str = concat!(
    "; suppress this line with // no-mistakes-disable-line ",
    "production-exports-only-used-by-tests -- runtime-resolved import boundary",
);

mod execution;
pub use execution::check_with_graph_and_session;

fn forwarded(
    symbols: &FileSymbols,
    export: &no_mistakes_core::codebase::ts_symbols::Export,
) -> bool {
    if export.separate_from_type_import(symbols)
        || traversal::namespace::paired_alias(symbols, export)
    {
        return false;
    }
    matches!(export.kind, ExportKind::ReExport { .. })
        || symbols
            .imports
            .iter()
            .any(|import| import.local == export.local.as_deref().unwrap_or(&export.name))
}

fn finding(
    root: &Path,
    application: &RuleDef,
    file: &Path,
    export: &no_mistakes_core::codebase::ts_symbols::Export,
) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: relative_slash_path(root, file),
        line: export.line.max(1) as usize,
        message: application.with_message(format!(
            "production export `{}` is imported only by configured tests or test helpers; move it into a configured test-helper root or remove its export. Production APIs should serve production code",
            export.name,
        )),
        import: None,
        target: Some(export.name.clone()), uncovered_lines: Vec::new()
    }
}

fn uncertain(
    root: &Path,
    application: &RuleDef,
    file: &Path,
    line: usize,
    reason: &str,
) -> RuleFinding {
    let advice = if reason.starts_with("Runtime-resolved import") {
        RUNTIME_RESOLVED_IMPORT_ADVICE
    } else if reason.starts_with("unresolved module selector") {
        ". Check the import path and module resolution. If the module is generated, generate it before running check or declare its specifier in generatedModules for a targeted diagnostic"
    } else if reason.starts_with("declared generated module")
        || reason.starts_with("computed dynamic import ")
        || reason.starts_with("computed require ")
    {
        ""
    } else if reason.starts_with("symbol consumers of ")
        || reason.starts_with("production export consumers for ")
    {
        ". Import each used export by name or destructure it directly from the load. Replace whole-module forwarding and computed keys with explicit member reads"
    } else {
        "; use explicit named imports and statically analyzable exports"
    };
    let detail = format!("cannot analyze production export importers: {reason}{advice}");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: relative_slash_path(root, file),
        line: line.max(1),
        message: application.with_message(detail),
        import: None,
        target: Some("unanalyzable".to_owned()),
    }
}

#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod nextjs_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod work_tests;

pub fn validate_rule(rule: &RuleDef, root: &Path) -> Result<()> {
    config::Selection::from_options(root, rule.strict_rule_options()?).map(drop)
}

pub fn uses_csharp_projects(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[std::path::PathBuf],
) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        let (Ok(options), Ok(filter)) = (
            config::Selection::new(root, rule),
            RulePathFilter::new(root, config, rule),
        ) else {
            return false;
        };
        files.iter().any(|file| {
            file.extension().is_some_and(|ext| ext == "cs")
                && options.production(file)
                && filter.is_match(file)
        })
    })
}

fn unread_glob_reason(root: &Path, unread: &UnreadGlob, export: &str) -> String {
    format!(
        "Runtime-resolved import.meta.glob at {}:{} may load `{export}`, which only tests import otherwise",
        relative_slash_path(root, &unread.importer),
        unread.glob.line,
    )
}
