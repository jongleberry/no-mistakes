//! Rule diagnostic emission for Go, C#, Swift, and Python held-client sites.
use super::RULE_ID;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::prepared::native_held::{Site, SiteKind};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_postgres_rules::held_client::options::{CompiledOptions, Options};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

struct Emitter<'a> {
    policy: Unanalyzable,
    prefix: Option<&'a str>,
    options: &'a Options,
    compiled: &'a CompiledOptions,
    diagnostics: &'a mut AnalysisDiagnostics,
}

impl Emitter<'_> {
    fn make(&self, file: &str, line: usize, body: &str, callee: Option<&str>, target: &str) -> RuleFinding {
        let message = self
            .prefix
            .map_or_else(|| body.to_owned(), |p| format!("{p}: {body}"));
        RuleFinding {
            rule: RULE_ID.into(),
            file: file.to_owned(),
            line,
            message,
            import: callee.map(ToOwned::to_owned),
            target: Some(target.into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }
    }

    fn emit_site(&mut self, file: &str, site: &Site) {
        let driver = site.lang.driver_name();
        let callee = Some(site.callee.as_str());
        match &site.kind {
            SiteKind::External { modules, .. }
                if modules
                    .iter()
                    .any(|m| self.compiled.is_external_module(m) && !self.options.allow_modules.contains(m)) =>
            {
                let body = format!("Release the {driver} connection before external I/O");
                let item = self.make(file, site.line, &body, callee, "external-call");
                // A helper with two kinds of external call has a site for each.
                if self.diagnostics.findings.last() != Some(&item) {
                    self.diagnostics.findings.push(item);
                }
            }
            SiteKind::External { modules, .. }
                if modules.iter().any(|m| {
                    self.compiled.is_external_module(m) || self.options.allow_modules.contains(m)
                }) => {}
            SiteKind::External {
                passes_held_pool: true,
                ..
            }
            | SiteKind::UnresolvedHelper => {
                let body = format!(
                    "Could not resolve imported helper `{}` while holding a {driver} connection",
                    site.callee
                );
                let item = self.make(file, site.line, &body, callee, "unanalyzable");
                self.diagnostics.unanalyzable(self.policy, item);
            }
            SiteKind::External {
                passes_held_pool: false,
                ..
            } => {}
            SiteKind::Concurrent { modules } | SiteKind::MaybeReleased { modules } => {
                let is_listed = |m: &String| {
                    self.compiled.is_external_module(m) && !self.options.allow_modules.contains(m)
                };
                if modules.iter().any(is_listed) {
                    let body = if matches!(site.kind, SiteKind::Concurrent { .. }) {
                        format!(
                            "Could not prove whether the {driver} connection is held until the goroutine with `{}` ends",
                            site.callee
                        )
                    } else {
                        format!(
                            "Could not prove whether the {driver} connection is still held at `{}`, because an earlier call received it",
                            site.callee
                        )
                    };
                    let item = self.make(file, site.line, &body, callee, "unanalyzable");
                    self.diagnostics.unanalyzable(self.policy, item);
                }
            }
            SiteKind::UncertainPool => {
                let body = format!(
                    "Could not prove pool identity for `{}` while holding a {driver} connection",
                    site.callee
                );
                let item = self.make(file, site.line, &body, callee, "unanalyzable");
                self.diagnostics.unanalyzable(self.policy, item);
            }
            SiteKind::UnprovenAcquisition => {
                let body = format!(
                    "Could not prove which {driver} pool `{}` acquires from, so its checkout is not tracked",
                    site.callee
                );
                let item = self.make(file, site.line, &body, callee, "unanalyzable");
                self.diagnostics.unanalyzable(self.policy, item);
            }
            SiteKind::HeldPoolQuery => {
                let body = format!(
                    "Reuse the held {driver} connection to avoid waiting for a second connection from the same pool"
                );
                let item = self.make(file, site.line, &body, callee, "held-pool-query");
                self.diagnostics.findings.push(item);
            }
        }
    }
}

pub(super) fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    options: &Options,
    compiled: &CompiledOptions,
    facts: &CheckFactMap,
    diagnostics: &mut AnalysisDiagnostics,
) -> Result<()> {
    let mut emitter = Emitter {
        policy: config.effective_rule_analysis(application)?.unanalyzable,
        prefix: application.message.as_deref(),
        options,
        compiled,
        diagnostics,
    };
    for path in
        crate::codebase::rules::selected_rule_files(root, config, application, &facts.files)?
    {
        let Some(entry) = facts.postgres().native_held.get(&path) else {
            continue;
        };
        let file = relative_slash_path(root, &path);
        match entry {
            Ok(sites) => {
                for site in sites {
                    emitter.emit_site(&file, site);
                }
            }
            Err(error) => {
                let item = emitter.make(&file, 1, error, None, "unanalyzable");
                emitter.diagnostics.unanalyzable(emitter.policy, item);
            }
        }
    }
    Ok(())
}
