use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::{Path, PathBuf};

pub(super) fn resource_fixture_root() -> tempfile::TempDir {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/resource-impact"),
    );
    no_mistakes_core::test_support::materialize_saved_fixture(&source)
}

pub(super) fn resource_plan_args(root: &Path, changed: PathBuf) -> PlanArgs {
    let mut args = crate::common::framework_args(root, TestFramework::Vitest);
    args.framework = None;
    args.changed_file = vec![changed];
    args.json = true;
    args
}
