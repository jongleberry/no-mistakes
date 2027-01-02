use super::RULE_ID;
use crate::postgres::prepared::held::SiteKind;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_postgres_rules::held_client::options::CompiledOptions;
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

fn finding(
    file: String,
    line: usize,
    message: String,
    import: Option<String>,
    target: &str,
) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file,
        line,
        message,
        import,
        target: Some(target.into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

fn format_message(prefix: Option<&str>, body: &str) -> String {
    with_message(prefix, body.to_owned())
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
    let policy = config.effective_rule_analysis(application)?.unanalyzable;
    let prefix = application.message.as_deref();
    for path in no_mistakes_core::codebase::rules::selected_rule_files(
        root,
        config,
        application,
        &facts.files,
    )? {
        let Some(sites) = facts.postgres().held.get(&path) else {
            continue;
        };
        let file = relative_slash_path(root, &path);
        let sites = match sites {
            Ok(sites) => sites,
            Err(error) => {
                complete = false;
                diagnostics.unanalyzable(
                    policy,
                    finding(file, 1, format_message(prefix, error), None, "unanalyzable"),
                );
                continue;
            }
        };
        for site in sites {
            if let (Some(usage), SiteKind::External { module, .. }) = (usage, &site.kind) {
                let entries = compiled.allow_entries(module);
                for (index, _) in entries.filter(|(_, external)| *external) {
                    usage.mark(index);
                }
            }
            match &site.kind {
                SiteKind::External { module, .. } if compiled.is_external_module(module) => {
                    let msg = format_message(
                        prefix,
                        "Release the SQLx connection before awaiting external I/O",
                    );
                    diagnostics.findings.push(finding(
                        file.clone(),
                        site.line,
                        msg,
                        Some(site.callee.clone()),
                        "external-call",
                    ));
                }
                SiteKind::External {
                    passes_held_pool: true,
                    ..
                }
                | SiteKind::UnresolvedHelper
                | SiteKind::UnresolvedIdentity
                | SiteKind::UnresolvedOwner
                | SiteKind::UnresolvedPool => {
                    let body = if site.kind == SiteKind::UnresolvedIdentity {
                        "Could not rule out a second checkout from the held SQLx pool. Release the connection before acquiring from another factory result".into()
                    } else if site.kind == SiteKind::UnresolvedOwner {
                        format!("Could not determine whether reassignment releases the SQLx connection `{}`. Pass a mutable reference to the helper and drop the owner explicitly", site.callee)
                    } else if site.kind == SiteKind::UnresolvedPool {
                        format!("Could not determine whether `{}` is a SQLx pool at acquire(). Annotate the binding with SQLx PgPool or the fully qualified non-pool type", site.callee)
                    } else {
                        format!(
                            "Could not resolve imported helper `{}` while holding a SQLx connection",
                            site.callee
                        )
                    };
                    diagnostics.unanalyzable(
                        policy,
                        finding(
                            file.clone(),
                            site.line,
                            format_message(prefix, &body),
                            Some(site.callee.clone()),
                            "unanalyzable",
                        ),
                    );
                }
                SiteKind::External {
                    passes_held_pool: false,
                    ..
                } => {}
                SiteKind::HeldPoolQuery => {
                    let msg = format_message(
                        prefix,
                        "Reuse the held SQLx connection to avoid waiting for a second connection from the same pool",
                    );
                    diagnostics.findings.push(finding(
                        file.clone(),
                        site.line,
                        msg,
                        Some(site.callee.clone()),
                        "held-pool-query",
                    ));
                }
            }
        }
    }
    Ok(complete)
}
