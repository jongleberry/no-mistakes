use super::super::shared::Target;
use super::next;
use crate::codebase::ts_symbols::Export;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::{resolve_config_path, vitest_root_config};
use crate::integration_tests::runner_config::{
    prepare_vitest_configs_with_catalog, ParsedRunnerConfigs, PreparedIntegrationRunnerConfigs,
    RunnerConfigSpec,
};
use crate::integration_tests::types::Framework;
use std::sync::Arc;

mod routes;

pub(super) fn contract(
    target: &Target,
    export: &Export,
    config: &NoMistakesConfig,
    vitest_active: bool,
) -> Option<&'static str> {
    if !next::is_default_value(export) {
        return routes::contract(target, export);
    }
    if vitest_active {
        return Some("vitest-config");
    }
    super::vite::vite_config(target, config).then_some("vite-config")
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
) -> anyhow::Result<(super::super::reverse::ReverseAnalysis, Selection)> {
    use super::super::reverse;
    let vitest = &config.tests.vitest;
    // A local name can resolve to the default export. Apply selection to the
    // resolved value in contract(), after the shared runner and symbol pass.
    if vitest.configs.is_none() && vitest.projects.is_empty() {
        return Ok((
            reverse::build_reverse_analysis(target)?,
            Selection::Inactive,
        ));
    }
    let mut owner = target.prepare_reverse()?;
    let (prepared, selected) = prepare(target, config, &owner.tsconfig_catalog);
    let (facts, selection) = collect(target, owner.graph_files.indexable(), prepared, selected);
    let plan = facts.plan();
    let (facts, omitted) = reverse::complete_reverse_facts(target, &mut owner, facts, plan)?;
    Ok((
        reverse::finish_reverse_analysis(target, &owner, facts, omitted),
        selection,
    ))
}

fn prepare(
    target: &Target,
    config: &NoMistakesConfig,
    tsconfig_catalog: &Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
) -> (PreparedIntegrationRunnerConfigs, bool) {
    let vitest = &config.tests.vitest;
    let visible = target.visible_paths.paths_for(&target.root);
    let mut prepared = prepare_vitest_configs_with_catalog(
        &target.root,
        config,
        visible.as_ref().as_slice(),
        Arc::clone(tsconfig_catalog),
        Arc::clone(&target.sources),
    );
    prepared
        .specs
        .retain(|spec| spec.framework == Framework::Vitest);
    // Discovery lists candidates in runner order. Explicit configs can select several.
    if vitest.configs.is_none() {
        prepared.specs.truncate(1);
        if let Some(raw) = vitest_root_config(&target.root, target.visible_files()) {
            let path = resolve_config_path(&target.root, &raw);
            if path == target.abs_file {
                return (prepared, true);
            }
            // A workspace owns project discovery even when a root config supplies options.
            if prepared.specs.is_empty() {
                prepared.specs.push(RunnerConfigSpec {
                    framework: Framework::Vitest,
                    raw,
                    path,
                });
            }
        }
    }
    let selected = prepared
        .specs
        .iter()
        .any(|spec| spec.path == target.abs_file);
    (prepared, selected)
}

// Runner configs and their imported helpers contribute ordinary reverse facts
// from the same programs used to expand the project list.
fn collect(
    target: &Target,
    files: &[std::path::PathBuf],
    prepared: PreparedIntegrationRunnerConfigs,
    selected: bool,
) -> (crate::codebase::ts_source::facts::TsFactMap, Selection) {
    use crate::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
    };
    use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan};
    let graph = TsFactPlan {
        module_reads: true,
        ..TsFactPlan::imports_and_symbols()
    };
    if selected || prepared.specs.is_empty() {
        return (
            super::super::reverse::collect_reverse_facts(target, files, graph),
            if selected {
                Selection::Active
            } else {
                Selection::Inactive
            },
        );
    }
    let prepared = Arc::new(prepared);
    let shared = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &target.session,
        &target.root,
        (Vec::new(), files.to_vec()),
        CheckFactPlan {
            graph,
            integration_runner_configs: Some(Arc::clone(&prepared)),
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
    let parsed = ParsedRunnerConfigs::with_files(shared.integration_runner_configs);
    let selection = match parsed.projects_for(&prepared, Framework::Vitest) {
        Ok(projects)
            if projects.iter().any(|project| {
                project
                    .additional_config()
                    .is_some_and(|path| resolve_config_path(&target.root, path) == target.abs_file)
            }) =>
        {
            Selection::Active
        }
        Ok(_) if parsed.unread_vitest(&prepared).is_empty() => Selection::Inactive,
        _ if project_config_name(&target.abs_file) => Selection::Unknown,
        _ => Selection::Inactive,
    };
    (facts, selection)
}

// Vitest's resolveTestProjectConfigs applies CONFIG_REGEXP to both explicit
// files and glob matches. Directory discovery uses a narrower extension list.
fn project_config_name(path: &std::path::Path) -> bool {
    static NAME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^vite(?:st)?(?:\.[a-zA-Z0-9_-]+)?\.config\.").unwrap()
    });
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| NAME.is_match(name))
}

pub(super) fn validate_component(target: &Target) -> anyhow::Result<()> {
    // Configured Vue projects project scripts and the generated default
    // export. The standalone parser cannot infer exports from raw markup.
    if target
        .abs_file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vue") || ext.eq_ignore_ascii_case("svelte"))
        && !target.sources.auto_vue(&target.abs_file)
    {
        let file = super::rel_str(&target.abs_file, &target.root);
        anyhow::bail!(
            "{file}: dead-exports does not support Vue or Svelte components. Use dependents to find importers."
        );
    }
    Ok(())
}
