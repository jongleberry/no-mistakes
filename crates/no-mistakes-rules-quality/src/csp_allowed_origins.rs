use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};

mod deferred_urls;
mod extract;
mod findings;
mod finite;
mod load;
mod policy;

pub use extract::collect;
use findings::{append_origin_diagnostics, csp_unanalyzable_finding, parse_error_finding};
pub use findings::{origins_from_payload, CollectedOrigins};
use findings::{OriginRef, UnanalyzableReason, UnanalyzableRef};
use load::load_policy;
pub use policy::ParsedOrigin;
use policy::{CspDirective, CspPolicySet};

pub const RULE_ID: &str = "csp-allowed-origins";

pub struct Application<'a> {
    pub csp_files: Vec<PathBuf>,
    pub self_origins: Vec<ParsedOrigin>,
    pub target_files: Vec<PathBuf>,
    pub message: Option<&'a str>,
    pub unanalyzable: Unanalyzable,
}

pub struct FileFacts<'a> {
    pub parse_error: Option<&'a str>,
    pub origins: &'a CollectedOrigins,
}

pub trait CspFacts {
    fn get(&self, path: &Path) -> Option<FileFacts<'_>>;
    fn is_indexable(&self, path: &Path) -> bool;
}

pub fn check_application(
    root: &Path,
    app: Application<'_>,
    facts: &impl CspFacts,
    sources: &impl RuleSources,
) -> Result<AnalysisDiagnostics> {
    let loaded = load_policy(root, &app.csp_files, facts, sources)?;
    let csp_label = app
        .csp_files
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect::<Vec<_>>()
        .join(", ");
    let mut diagnostics = AnalysisDiagnostics::default();
    for (csp_file, unread) in &loaded.unanalyzable {
        diagnostics.unanalyzable(
            app.unanalyzable,
            csp_unanalyzable_finding(csp_file, *unread, app.message),
        );
    }
    for path in &app.target_files {
        let file = relative_slash_path(root, path);
        let Some(file_facts) = facts.get(path) else {
            anyhow::bail!("{RULE_ID}: missing prepared facts for {file}");
        };
        if file_facts.parse_error.is_some() {
            let finding = parse_error_finding(&file, &csp_label, app.message);
            diagnostics.unanalyzable(app.unanalyzable, finding);
            continue;
        }
        let origins = file_facts.origins;
        append_origin_diagnostics(
            &mut diagnostics,
            &file,
            origins,
            &loaded,
            &app,
            facts,
            &csp_label,
        );
    }
    Ok(diagnostics)
}

#[cfg(test)]
mod findings_tests;
#[cfg(test)]
mod finite_tests;
