#[path = "../common/mod.rs"]
pub(crate) mod common;

pub fn ensure_hooks() {
    no_mistakes_core::tests::hooks::install(&no_mistakes_test_plan::CLI_HOOKS);
}

mod configured_plan;
mod deleted_imports_tests;
mod importers_test_impact;
mod package_manifest;
mod plan_resources;
mod prepared_plan;
mod swift_prefix_plan_tests;
mod xcode;
