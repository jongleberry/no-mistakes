use super::super::frameworks::framework_present;
use super::super::ImpactedChecksArgs;
use anyhow::Result;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::tests::prepared_plan::{PreparedTestPlanInputs, PreparedTestPlanRequest};
use no_mistakes_core::tests::TestFramework;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct PreparedImpactedChecks {
    pub(super) frameworks: Vec<TestFramework>,
    pub(super) changed_files: Vec<String>,
    pub(super) missing: BTreeSet<String>,
    request: PreparedRequest,
}

enum PreparedRequest {
    GenericOnly(Box<PreparedTestPlanInputs>),
    Prepared(Box<PreparedTestPlanRequest>),
}

impl PreparedImpactedChecks {
    // Generic commands match resolved paths, while the report shares the
    // planner's lexical change inventory even if we skipped graph preparation.
    pub(super) fn reported_changes(self) -> Vec<String> {
        let collected = match &self.request {
            PreparedRequest::GenericOnly(inputs) => &inputs.collected,
            PreparedRequest::Prepared(prepared) => &prepared.collected,
        };
        if collected.manual_aliases.is_empty() {
            return self.changed_files;
        }
        sorted_unique(
            collected
                .inventory_files
                .iter()
                .map(|file| relative_slash(self.root(), file)),
        )
    }

    pub(super) fn config(&self) -> &NoMistakesConfig {
        match &self.request {
            PreparedRequest::GenericOnly(inputs) => &inputs.config,
            PreparedRequest::Prepared(prepared) => &prepared.config,
        }
    }

    pub(super) fn root(&self) -> &Path {
        match &self.request {
            PreparedRequest::GenericOnly(inputs) => &inputs.root,
            PreparedRequest::Prepared(prepared) => &prepared.root,
        }
    }

    pub(super) fn unknown_files(&self) -> &[no_mistakes_core::tests::Warning] {
        match &self.request {
            PreparedRequest::GenericOnly(inputs) => &inputs.collected.unknown_files,
            PreparedRequest::Prepared(prepared) => &prepared.collected.unknown_files,
        }
    }

    pub(super) fn source_store(
        &self,
    ) -> std::sync::Arc<no_mistakes_core::codebase::ts_source::SourceStore> {
        match &self.request {
            PreparedRequest::GenericOnly(inputs) => {
                inputs.visible_paths.source_store_for(&inputs.root)
            }
            PreparedRequest::Prepared(prepared) => {
                prepared.visible_paths.source_store_for(&prepared.root)
            }
        }
    }

    pub(super) fn prepared_request(&self) -> Option<&PreparedTestPlanRequest> {
        match &self.request {
            PreparedRequest::GenericOnly(_) => None,
            PreparedRequest::Prepared(prepared) => Some(prepared),
        }
    }

    pub(super) fn stats(&self) -> super::PlanStats {
        match &self.request {
            PreparedRequest::GenericOnly(_) => super::PlanStats {
                framework_discoveries: 0,
                graph_builds: 0,
            },
            PreparedRequest::Prepared(prepared) => super::PlanStats {
                framework_discoveries: prepared.framework_discovery_count(),
                graph_builds: prepared.graph_build_count(),
            },
        }
    }
}

pub(super) fn prepare_impacted_checks(args: &ImpactedChecksArgs) -> Result<PreparedImpactedChecks> {
    let plan_args = super::args::plan_args_for(args, None);
    let mut inputs = PreparedTestPlanInputs::prepare(&plan_args)?;
    let frameworks = if args.generic_only {
        Default::default()
    } else {
        configured_frameworks(&inputs.root, &inputs.config, inputs.root_visible_paths())
    };
    if frameworks.contains(&TestFramework::Cargo) {
        inputs.include_cargo_plan();
    }
    let changed_files = sorted_unique(
        inputs
            .collected
            .files
            .iter()
            .map(|file| relative_slash(&inputs.root, file)),
    );
    // Append-style checks must skip files that no longer exist, while
    // whole-project checks still trigger for them.
    let missing = inputs
        .collected
        .files
        .iter()
        .filter(|file| !file.exists())
        .map(|file| relative_slash(&inputs.root, file))
        .collect();
    let needs_graph =
        super::entrypoints::needs_entrypoint_traversal(&inputs.config, &changed_files);
    let request = if (args.generic_only || frameworks.is_empty()) && !needs_graph {
        // Commands that configure `entrypoints` validate their inputs even when the graph is skipped.
        if !changed_files.is_empty()
            && inputs
                .config
                .checks
                .commands
                .iter()
                .any(|def| !def.entrypoints.is_empty() && !(args.skip_always && def.always))
        {
            inputs.validate_inputs()?;
        }
        PreparedRequest::GenericOnly(Box::new(inputs))
    } else {
        PreparedRequest::Prepared(Box::new(inputs.finish()?))
    };

    Ok(PreparedImpactedChecks {
        frameworks,
        changed_files,
        missing,
        request,
    })
}

fn configured_frameworks(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<TestFramework> {
    [
        TestFramework::Dotnet,
        TestFramework::Vitest,
        TestFramework::Playwright,
        TestFramework::Swift,
        TestFramework::Python,
        TestFramework::Go,
        TestFramework::Cargo,
        TestFramework::Rails,
        TestFramework::Php,
        TestFramework::Java,
        TestFramework::Kotlin,
        TestFramework::Elixir,
        TestFramework::Dart,
        TestFramework::Bun,
        TestFramework::Node,
        TestFramework::Jest,
    ]
    .into_iter()
    .filter(|framework| framework_present(root, config, *framework, visible_paths))
    .collect()
}

fn sorted_unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let set: BTreeSet<String> = values.collect();
    set.into_iter().collect()
}

fn relative_slash(root: &Path, path: &Path) -> String {
    no_mistakes_core::codebase::ts_source::relative_slash_path(root, path)
}
