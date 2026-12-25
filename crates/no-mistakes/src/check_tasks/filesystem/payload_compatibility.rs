use anyhow::Result;
use no_mistakes::codebase::rules::{self, analysis_policy::AnalysisDiagnostics};
use no_mistakes::config::v2::{Effort, NoMistakesConfig, Unanalyzable};
use std::path::{Path, PathBuf};

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    enabled: bool,
    files: &[PathBuf],
    prepared: rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    // The findings-only path drops advisories even at max effort.
    if !enabled || !needs_diagnostics(config)? {
        return super::download_integrity::run(
            root,
            config,
            enabled,
            files,
            prepared,
            facts,
            defer_suppression,
        );
    }
    let mut output = no_mistakes::perf_trace::rule(
        "analysis.filesystem_rules.declared-payload-compatibility",
        || {
            rules::declared_payload_compatibility::diagnostics_with_files_and_sources(
                root,
                config,
                files,
                &prepared.sources,
                defer_suppression,
            )
        },
    )?;
    // Keep both channels from this evaluation; the remaining dispatch must not
    // evaluate the same contracts again to discover advisories at finalization.
    let mut remaining = config.clone();
    super::handled::mark(&mut remaining, |id| {
        id == rules::declared_payload_compatibility::RULE_ID
    });
    let rest = super::download_integrity::run(
        root,
        &remaining,
        enabled,
        files,
        prepared,
        facts,
        defer_suppression,
    )?;
    output.findings.extend(rest.findings);
    output.advisories.extend(rest.advisories);
    output.suppressed.extend(rest.suppressed);
    no_mistakes::codebase::rules::analysis_policy::dedup_findings(&mut output.findings);
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}

fn needs_diagnostics(config: &NoMistakesConfig) -> Result<bool> {
    if !rules::rule_enabled(config, rules::declared_payload_compatibility::RULE_ID) {
        return Ok(false);
    }
    for rule in config
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.rule == rules::declared_payload_compatibility::RULE_ID)
    {
        let policy = config.effective_rule_analysis(rule)?;
        if policy.effort == Effort::Low || policy.unanalyzable == Unanalyzable::Advise {
            return Ok(true);
        }
    }
    Ok(false)
}
