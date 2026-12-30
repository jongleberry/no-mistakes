use anyhow::Result;
use no_mistakes::codebase::rules::{self, analysis_policy::AnalysisDiagnostics};
use no_mistakes::config::v2::NoMistakesConfig;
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
    let complexity = enabled && rules::rule_enabled(config, rules::COMPLEXITY);
    let coverage_patch = enabled && rules::rule_enabled(config, rules::COVERAGE_PATCH);
    let crap = enabled && rules::rule_enabled(config, rules::CRAP);
    let duplication = enabled && rules::rule_enabled(config, rules::DUPLICATION);
    if !complexity && !crap && !duplication && !coverage_patch {
        return super::dynamodb::run(
            root,
            config,
            enabled,
            files,
            prepared,
            facts,
            defer_suppression,
        );
    }
    let mut output = AnalysisDiagnostics::default();
    if complexity {
        output.append(no_mistakes::perf_trace::rule(
            "analysis.filesystem_rules.complexity",
            || {
                rules::complexity::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
    }
    if coverage_patch {
        output.append(no_mistakes::perf_trace::rule(
            "analysis.filesystem_rules.coverage_patch",
            || {
                rules::coverage_patch::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
    }
    if crap {
        output.append(no_mistakes::perf_trace::rule(
            "analysis.filesystem_rules.crap",
            || {
                rules::crap::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
    }
    let mut remaining = config.clone();
    super::handled::mark(&mut remaining, |id| {
        matches!(
            id,
            rules::COMPLEXITY | rules::COVERAGE_PATCH | rules::CRAP | rules::DUPLICATION
        )
    });
    let sources = prepared.sources.clone();
    let owned_session = (duplication
        && rules::rule_enabled(config, rules::test_no_duplicate_bodies::RULE_ID)
        && prepared.session.is_none())
    .then(|| {
        no_mistakes::codebase::analysis_session::AnalysisSession::new(sources.observer().cloned())
    });
    let session = prepared.session.or(owned_session.as_deref());
    let prepared = rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
        session,
        ..prepared
    };
    let rest = super::dynamodb::run(
        root,
        &remaining,
        enabled,
        files,
        prepared,
        facts,
        defer_suppression,
    )?;
    output.append(rest);
    if duplication {
        output.append(no_mistakes::perf_trace::rule(
            "analysis.filesystem_rules.duplication",
            || {
                rules::duplication::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &sources,
                    session,
                    defer_suppression,
                )
            },
        )?);
    }
    no_mistakes::codebase::rules::analysis_policy::dedup_findings(&mut output.findings);
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}
