use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::allow_audit::is_literal_file;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_reliability::Allowlist;
pub(crate) use no_mistakes_rules_testing::test_reliability::{
    ast, options, Location, Shape, SourceDemand,
};
pub use no_mistakes_rules_testing::test_reliability::{PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod bun;
mod collectors;
mod findings;
mod imported_projects;
mod scope;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
mod unread;

use collectors::{check_file, rule_settings, RuleSettings};
use findings::RuleContext;
pub use scope::required_files;
use unread::Unread;

pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    super::rule_enabled(config, TEST_NO_RETRIES)
        || super::rule_enabled(config, PLAYWRIGHT_NO_SERIAL)
}

#[doc(hidden)]
pub struct Inputs<'a> {
    pub root: &'a Path,
    pub snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: Option<&'a CheckFactMap>,
    pub session: Option<&'a AnalysisSession>,
}

pub(crate) fn check_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: Inputs<'_>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(rule_id, config, inputs, true).map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: Inputs<'_>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let paths = scope::ConfigPaths::new(inputs.root, config)?;
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(rule_id) {
        let mut batch = run_application(rule_id, config, rule, &paths, &inputs)?;
        if !defer_suppression {
            super::suppress_rule_findings_with_sources(
                inputs.root,
                &mut batch.findings,
                inputs.sources,
            );
            super::suppress_rule_findings_with_sources(
                inputs.root,
                &mut batch.advisories,
                inputs.sources,
            );
        }
        diagnostics.append(batch);
    }
    diagnostics.findings.sort();
    diagnostics.findings.dedup();
    diagnostics.advisories.sort();
    diagnostics.advisories.dedup();
    Ok(diagnostics)
}

fn run_application(
    rule_id: &str,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    paths: &scope::ConfigPaths,
    inputs: &Inputs<'_>,
) -> Result<AnalysisDiagnostics> {
    let RuleSettings {
        max_retries,
        allowlist,
        test_commands,
        factory_files,
        fixtures,
    } = rule_settings(rule_id, rule)?;
    let fixtures = options::compile_fixtures(rule_id, fixtures)?;
    let audit = super::allow_audit::ExceptionAudit::new_files(
        inputs.root,
        config,
        rule,
        inputs.sources,
        "allowlist",
        allowlist.selectors.iter().map(|selector| {
            // Only a path without glob syntax names a file that can be deleted.
            let file = Some(selector.path()).filter(|path| is_literal_file(path));
            (
                selector.label(),
                file.map(str::to_owned).into_iter().collect(),
            )
        }),
    );
    let files = super::selected_rule_files_with_sources(
        inputs.root,
        config,
        rule,
        inputs.files,
        inputs.sources,
    )?;
    let ctx = RuleContext {
        unread: Unread {
            root: inputs.root,
            rule,
            files: &files,
            paths,
            factory_files: &factory_files,
            facts: inputs.facts,
            policy: config.effective_rule_analysis(rule)?.unanalyzable,
        },
        audit: &audit,
        id: rule_id,
        max_retries,
        allowlist: &allowlist,
        fixtures: &fixtures,
    };
    let batches: Result<Vec<_>> = files
        .par_iter()
        .map(|path| {
            check_file(
                path,
                rule_id,
                rule,
                paths,
                inputs,
                &ctx,
                &factory_files,
                &test_commands,
            )
        })
        .collect();
    let mut output = bun::diagnostics(inputs, &files, &ctx);
    for batch in batches?.into_iter().flatten() {
        output.append(batch);
    }
    output.findings.sort();
    output.findings.dedup();
    output.advisories.sort();
    output.advisories.dedup();
    if let Some(message) = &rule.message {
        for finding in output.findings.iter_mut().chain(&mut output.advisories) {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
    }
    output.findings.extend(audit.finish_scoped(
        inputs.sources,
        || super::selected_files::coverage_scope(inputs.root, config, rule, inputs.sources),
        || inputs.snapshot.git_index_paths_for(inputs.root),
        |path| {
            paths
                .source(inputs.root, path, rule, &factory_files)
                .is_some()
                || (rule_id == TEST_NO_RETRIES
                    && (paths.workflow(path) || paths.native(path, rule) || bun::is_config(path)))
        },
        |index, path| match &allowlist.selectors[index] {
            options::Selector::Path(pattern) => {
                pattern.is_match(relative_slash_path(inputs.root, path))
            }
            options::Selector::Project(_) => true,
        },
    )?);
    Ok(output)
}
