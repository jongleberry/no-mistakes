//! Rule diagnostic emission for Go, C#, Swift, and Python held-client sites.
use super::RULE_ID;
use crate::postgres::prepared::native_held::{Site, SiteKind};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_postgres_rules::held_client::options::CompiledOptions;
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

struct Emitter<'a> {
    policy: Unanalyzable,
    prefix: Option<&'a str>,
    compiled: &'a CompiledOptions,
    usage: Option<&'a AllowUsage>,
    diagnostics: &'a mut AnalysisDiagnostics,
}

impl Emitter<'_> {
    fn make(
        &self,
        file: &str,
        line: usize,
        body: &str,
        callee: Option<&str>,
        target: &str,
    ) -> RuleFinding {
        let message = with_message(self.prefix, body.to_owned());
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
                if modules.iter().any(|m| self.compiled.is_external_module(m)) =>
            {
                let body = format!("Release the {driver} connection before external I/O");
                let item = self.make(file, site.line, &body, callee, "external-call");
                // A helper with two kinds of external call has a site for each.
                if self.diagnostics.findings.last() != Some(&item) {
                    self.diagnostics.findings.push(item);
                }
            }
            SiteKind::External {
                modules,
                passes_held_pool,
            } if modules
                .iter()
                .any(|m| self.compiled.allow_entries(m).next().is_some()) =>
            {
                // Without the entry the call is external I/O, or a helper that gets the pool.
                let entries = modules.iter().flat_map(|m| self.compiled.allow_entries(m));
                for (index, _) in entries.filter(|(_, external)| *external || *passes_held_pool) {
                    self.usage.inspect(|usage| usage.mark(index));
                }
            }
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
            SiteKind::Concurrent { modules } | SiteKind::MaybeReleased { modules, .. } => {
                if modules.iter().any(|m| self.compiled.is_external_module(m)) {
                    let body = match &site.kind {
                        SiteKind::Concurrent { .. } => format!(
                            "Could not prove whether the {driver} connection is held until the goroutine with `{}` ends",
                            site.callee
                        ),
                        SiteKind::MaybeReleased { by_call: true, .. } => format!(
                            "Could not prove whether the {driver} connection is still held at `{}`, because an earlier call received it",
                            site.callee
                        ),
                        _ => format!(
                            "Could not prove whether the {driver} connection is still held at `{}`",
                            site.callee
                        ),
                    };
                    let item = self.make(file, site.line, &body, callee, "unanalyzable");
                    self.diagnostics.unanalyzable(self.policy, item);
                } else {
                    for (index, _) in modules
                        .iter()
                        .flat_map(|m| self.compiled.allow_entries(m))
                        .filter(|(_, external)| *external)
                    {
                        self.usage.inspect(|usage| usage.mark(index));
                    }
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

/// False when a selected file could not be read, so an unused entry proves nothing.
pub(super) fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    compiled: &CompiledOptions,
    usage: Option<&AllowUsage>,
    facts: &CheckFactMap,
    diagnostics: &mut AnalysisDiagnostics,
) -> Result<bool> {
    let mut complete = true;
    let mut emitter = Emitter {
        policy: config.effective_rule_analysis(application)?.unanalyzable,
        prefix: application.message.as_deref(),
        compiled,
        usage,
        diagnostics,
    };
    for path in no_mistakes_core::codebase::rules::selected_rule_files(
        root,
        config,
        application,
        &facts.files,
    )? {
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
                complete = false;
                let item = emitter.make(&file, 1, error, None, "unanalyzable");
                emitter.diagnostics.unanalyzable(emitter.policy, item);
            }
        }
    }
    Ok(complete)
}
