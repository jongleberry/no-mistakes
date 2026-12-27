// Go reserves testdata for package inputs. Even when the filename is
// computed, select the owning tests without claiming any file read.
fn go_testdata(
    root: &Path,
    prepared: &PreparedTestPlanRequest,
    tests: &HashSet<std::path::PathBuf>,
) -> Vec<SelectedTest> {
    use crate::tests::configured_plan_candidates::selected_from_paths;
    let mut inputs = std::collections::BTreeMap::new();
    for file in prepared
        .changed_files
        .iter()
        .chain(&prepared.collected.deleted)
    {
        for dir in file
            .ancestors()
            .skip(1)
            .filter(|dir| dir.ends_with("testdata"))
        {
            if let Some(package) = dir.parent() {
                inputs
                    .entry(package)
                    .or_insert_with(std::collections::BTreeSet::new)
                    .insert(file);
            }
        }
    }
    let mut selected = Vec::new();
    if !inputs.is_empty() {
        for test in tests.iter().filter(|test| {
            test.file_name()
                .is_some_and(|name| name.as_encoded_bytes().ends_with(b"_test.go"))
        }) {
            if let Some(files) = test.parent().and_then(|dir| inputs.get(dir)) {
                for file in files {
                    selected.extend(selected_from_paths(
                        root,
                        std::slice::from_ref(test),
                        "go-testdata",
                        Some(file),
                    ));
                }
            }
        }
        selected.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    }
    selected
}
