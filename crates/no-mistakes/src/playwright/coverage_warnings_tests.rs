use super::is_runtime_backend_source;
use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::load_v2_config;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/playwright-backend-unreachable-filter/fixture",
        ),
    )
}

#[test]
fn filters_non_runtime_and_deleted_backend_paths_and_ignores_temp_dir_names() {
    let root = fixture_root();
    let config = load_v2_config(&root, None).unwrap();
    let test_filter = TestFileFilter::new(&root, &config);
    let spec_path = root.join("playwright/home.spec.ts");
    let mut discovered_specs = HashSet::new();
    discovered_specs.insert(spec_path.as_path());

    for skipped in [
        "backend/src/deleted.ts",
        "backend/AGENTS.md",
        "backend/migrations/001.sql",
        "backend/src/types.d.ts",
        "backend/test-helpers/seed.ts",
        "backend/src/foo.test.ts",
        "backend/src/vitest.setup.ts",
        "playwright/home.spec.ts",
    ] {
        let candidate = root.join(skipped);
        assert!(
            !is_runtime_backend_source(&root, &candidate, &test_filter, &discovered_specs),
            "expected {skipped} to be skipped"
        );
    }

    let runtime = root.join("backend/src/unreached.ts");
    assert!(is_runtime_backend_source(
        &root,
        &runtime,
        &test_filter,
        &discovered_specs
    ));

    // Temp parent directory names outside `--root` must not trigger repo-relative directory filters.
    let virtual_root = normalize_path(&root.join("backend"));
    let helper_named_parent = root.join("backend/src/unreached.ts");
    assert!(!is_runtime_backend_source(
        &virtual_root,
        &root.join("backend/test-helpers/seed.ts"),
        &test_filter,
        &discovered_specs
    ));
    assert!(is_runtime_backend_source(
        &virtual_root,
        &helper_named_parent,
        &test_filter,
        &discovered_specs
    ));
}
