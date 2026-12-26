use super::split_python_support;
use crate::codebase::test_discovery::DiscoveredTests;
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::{Path, PathBuf};

/// The inventory can outlive a deleted file. What could not be read is
/// reported, and proves nothing about the helpers.
#[test]
fn unread_python_files_are_reported_and_keep_helpers_planned() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/python-test-helpers/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let helper = root.join("tests/factories.py");
    let missing = root.join("tests/missing.py");
    let config = root.join("pytest.ini");
    let split = |unread: &[&PathBuf]| {
        let mut files = VisiblePathSnapshot::new(&root).paths_for(&root).to_vec();
        files.extend(unread.iter().map(|path| path.to_path_buf()));
        let sources = VisiblePathSnapshot::from_paths(&root, &files).source_store_for(&root);
        let mut discovered = DiscoveredTests {
            tests: vec![helper.clone(), missing.clone()],
            ..Default::default()
        };
        split_python_support(&root, &sources, &mut discovered);
        let errors: Vec<_> = sources.python_fixture_errors().into_keys().collect();
        (discovered.tests, discovered.support, errors)
    };

    let (tests, support, errors) = split(&[&missing]);
    assert_eq!(tests, std::slice::from_ref(&missing));
    assert!(support.contains(&helper));
    assert_eq!(errors, std::slice::from_ref(&missing));

    // An unread configuration could give the tests other names.
    let (tests, support, errors) = split(&[&missing, &config]);
    assert_eq!(tests, [helper.clone(), missing.clone()]);
    assert!(support.is_empty());
    assert_eq!(errors, [config.clone(), missing.clone()]);
}
