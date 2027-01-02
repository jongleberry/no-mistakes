use super::super::shared::Target;
use super::next;
use crate::codebase::ts_symbols::Export;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::resolve_config_path;
use crate::integration_tests::runner_config::{
    ParsedRunnerConfigs, PreparedIntegrationRunnerConfigs,
};
use crate::integration_tests::types::Framework;
use std::sync::{Arc, OnceLock};

mod routes;
mod tools;
mod vitest;

pub(super) type ToolContract = OnceLock<Option<&'static str>>;

fn tool_contract_reason(
    target: &Target,
    config: &NoMistakesConfig,
    tool_contract: &ToolContract,
) -> Option<&'static str> {
    *tool_contract.get_or_init(|| tools::contract(target, config))
}

pub(super) fn contract(
    target: &Target,
    export: &Export,
    config: &NoMistakesConfig,
    vitest_active: bool,
    commonjs: bool,
    tool_contract: &ToolContract,
) -> Option<&'static str> {
    if !next::is_default_value(export) {
        if commonjs {
            if let Some(reason) = tool_contract_reason(target, config, tool_contract) {
                return Some(reason);
            }
        }
        return routes::contract(target, export);
    }
    if vitest_active {
        return Some("vitest-config");
    }
    super::vite::vite_config(target, config)
        .then_some("vite-config")
        .or_else(|| tool_contract_reason(target, config, tool_contract))
}

#[derive(PartialEq)]
pub(super) enum Selection {
    Active,
    Unknown,
    Inactive,
}

pub(super) fn analyze(
    target: &Target,
    config: &NoMistakesConfig,
) -> anyhow::Result<(
    super::super::reverse::ReverseAnalysis,
    Selection,
    Option<Arc<super::StorybookCollector>>,
)> {
    use super::super::reverse;
    let storybook = super::StorybookCollector::for_target(target, config);
    let vitest_cfg = &config.tests.vitest;
    let has_vitest = vitest_cfg.configs.is_some() || !vitest_cfg.projects.is_empty();
    // A local name can resolve to the default export. Apply selection to the
    // resolved value in contract(), after the shared runner and symbol pass.
    if !has_vitest && storybook.is_none() {
        return Ok((
            reverse::build_reverse_analysis(target)?,
            Selection::Inactive,
            None,
        ));
    }
    let mut owner = target.prepare_reverse()?;
    let (prepared, selected) = if has_vitest {
        let (p, sel) = vitest::prepare(target, config, &owner.tsconfig_catalog);
        (Some(p), sel)
    } else {
        (None, false)
    };
    let (facts, selection) = collect(
        target,
        owner.graph_files.indexable(),
        prepared,
        selected,
        storybook.clone(),
    );
    let plan = facts.plan();
    let (facts, omitted) = reverse::complete_reverse_facts(target, &mut owner, facts, plan)?;
    Ok((
        reverse::finish_reverse_analysis(target, &owner, facts, omitted),
        selection,
        storybook,
    ))
}

// Runner configs and their imported helpers contribute ordinary reverse facts
// from the same programs used to expand the project list.
fn collect(
    target: &Target,
    files: &[std::path::PathBuf],
    prepared: Option<PreparedIntegrationRunnerConfigs>,
    selected: bool,
    storybook: Option<Arc<super::StorybookCollector>>,
) -> (crate::codebase::ts_source::facts::TsFactMap, Selection) {
    use crate::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
    };
    use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan};
    let graph = TsFactPlan {
        module_reads: true,
        ..TsFactPlan::imports_and_symbols()
    };
    let runner_configs = prepared
        .filter(|p| !selected && !p.specs.is_empty())
        .map(Arc::new);
    if runner_configs.is_none() && storybook.is_none() {
        return (
            super::super::reverse::collect_reverse_facts(target, files, graph),
            if selected {
                Selection::Active
            } else {
                Selection::Inactive
            },
        );
    }
    let graph_context = TsFactContext {
        storybook_dead_exports: storybook,
        ..Default::default()
    };
    let shared = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &target.session,
        &target.root,
        (Vec::new(), files.to_vec()),
        CheckFactPlan {
            graph,
            graph_context,
            integration_runner_configs: runner_configs.clone(),
            ..Default::default()
        },
        None,
        Arc::clone(&target.sources),
    );
    let facts = TsFactMap::from_shared_iter_with_plan(
        shared
            .ts
            .iter()
            .map(|(path, file)| (path.clone(), Arc::clone(&file.ts))),
        graph,
    );
    let selection = match runner_configs {
        None if selected => Selection::Active,
        None => Selection::Inactive,
        Some(prepared) => {
            let parsed = ParsedRunnerConfigs::with_files(shared.integration_runner_configs);
            match parsed.projects_for(&prepared, Framework::Vitest) {
                Ok(projects)
                    if projects.iter().any(|project| {
                        project.additional_config().is_some_and(|path| {
                            resolve_config_path(&target.root, path) == target.abs_file
                        })
                    }) =>
                {
                    Selection::Active
                }
                Ok(_) if parsed.unread_vitest(&prepared).is_empty() => Selection::Inactive,
                _ if vitest::project_config_name(&target.abs_file) => Selection::Unknown,
                _ => Selection::Inactive,
            }
        }
    };
    (facts, selection)
}
