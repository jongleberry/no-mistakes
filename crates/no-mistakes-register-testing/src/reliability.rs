use anyhow::Result;
use no_mistakes_core::codebase::rules::allow_audit::{is_literal_file, ExceptionAudit};
use no_mistakes_core::codebase::rules::rule_set::TestReliabilityRule;
use no_mistakes_core::codebase::rules::test_reliability::{scope, Inputs};
use no_mistakes_core::codebase::rules::{coverage_scope, selected_rule_files_with_sources};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use no_mistakes_rules_testing::test_reliability::options::{self, Allowlist};
use no_mistakes_rules_testing::test_reliability::{
    Location, Shape, SourceDemand, PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES,
};
use rayon::prelude::*;

mod bun;
mod collectors;
mod findings;
mod imported_projects;
mod unread;

use collectors::{check_file, rule_settings, RuleSettings};
use findings::RuleContext;
use unread::Unread;

pub(super) const RULE: TestReliabilityRule = TestReliabilityRule {
    diagnostics_prepared: |rule_id, config, inputs, defer_suppression| {
        diagnostics_prepared(rule_id, config, inputs, defer_suppression)
    },
    collect_reliability: no_mistakes_rules_testing::test_reliability::ast::collect,
    has_local_project_list_exports:
        no_mistakes_rules_testing::test_reliability::ast::has_local_project_list_exports,
    collect_exported_project_lists:
        no_mistakes_rules_testing::test_reliability::ast::collect_exported_project_lists,
};

fn diagnostics_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: &Inputs<'_>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let paths = scope::ConfigPaths::new(inputs.root, config)?;
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(rule_id) {
        let mut batch = run_application(rule_id, config, rule, &paths, inputs)?;
        if !defer_suppression {
            suppress_rule_findings_with_sources(inputs.root, &mut batch.findings, inputs.sources);
            suppress_rule_findings_with_sources(inputs.root, &mut batch.advisories, inputs.sources);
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
    let audit = ExceptionAudit::new_files(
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
    let files =
        selected_rule_files_with_sources(inputs.root, config, rule, inputs.files, inputs.sources)?;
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
        || coverage_scope(inputs.root, config, rule, inputs.sources),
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
