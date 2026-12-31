use crate::tests::plan::relative_path;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use std::path::Path;

#[doc(hidden)]
pub mod cargo_docs;
#[doc(hidden)]
pub mod cargo_plan;
#[doc(hidden)]
pub mod cargo_plan_classify;
#[doc(hidden)]
pub mod cargo_plan_entries;
#[doc(hidden)]
pub mod cargo_plan_targets;
#[doc(hidden)]
pub mod dotnet_owners;
#[doc(hidden)]
pub mod fallback;
pub mod lockfile_seeds;
#[doc(hidden)]
pub mod native_fallback;
#[doc(hidden)]
pub mod native_fallback_lang;
#[doc(hidden)]
pub mod possible_consumers;
#[doc(hidden)]
pub mod project_candidates;
#[doc(hidden)]
pub mod project_consumers;
#[doc(hidden)]
pub mod project_traversal;
#[doc(hidden)]
pub mod setup_projects;
pub mod vitest_setup_fallback;
pub(super) use vitest_setup_fallback::scope::extensions::is_module as is_jest_module;
#[doc(hidden)]
pub mod vitest_setup_groups;

pub use crate::tests::plan_config::{
    compile_globset, configured_environment, framework_name, UNTRACED_DELETED_FILE_WARNING,
};
pub use cargo_plan::{
    cargo_fallback_selection, cargo_upgrade_fallback_targets, CargoFallbackInputs,
};
pub use cargo_plan_targets::CargoPlanView;
pub use possible_consumers::{setup_consumers, storage_consumers};
pub use project_consumers::ProjectConsumers;
pub use setup_projects::candidates as project_dependents;

#[doc(hidden)]
pub fn attach_targets(
    plan: &mut crate::tests::TestPlan,
    root: &Path,
    discovered: &DiscoveredTests,
) {
    for test in &mut plan.selected_tests {
        if test.targets.is_empty() {
            let path = crate::config::resolve(root, Path::new(&test.test_file));
            if let Some(targets) = discovered.targets_by_path.get(&path) {
                test.targets = targets.clone();
            }
        }
    }
    attach_command_warnings(plan, root, discovered);
}

#[doc(hidden)]
pub fn attach_command_warnings(
    plan: &mut crate::tests::TestPlan,
    root: &Path,
    discovered: &DiscoveredTests,
) {
    let command_warnings = plan.selected_tests.iter().filter_map(|test| {
        let path = crate::config::resolve(root, Path::new(&test.test_file));
        let warning = discovered.command_warnings.get(&path)?;
        Some(crate::tests::Warning {
            r#type: warning.r#type.clone(),
            message: warning.message.clone(),
            file: warning.file.clone(),
            line: None,
        })
    });
    crate::tests::push_unique_warnings(&mut plan.warnings, command_warnings);
}
