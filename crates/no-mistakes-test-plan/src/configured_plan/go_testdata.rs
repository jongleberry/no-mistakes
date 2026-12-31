// Go reserves testdata for package inputs. Even when the filename is
// computed, select the owning tests without claiming any file read.
fn go_testdata(
    root: &Path,
    prepared: &PreparedTestPlanRequest,
    tests: &HashSet<std::path::PathBuf>,
) -> Vec<SelectedTest> {
    use no_mistakes_core::tests::configured_plan_candidates::selected_from_paths;
    let mut inputs = std::collections::BTreeMap::new();
    let links = prepared.source_store().plan_links.get();
    for file in prepared
        .changed_files
        .iter()
        .chain(&prepared.collected.deleted)
    {
        let aliases = links
            .into_iter()
            .flat_map(|inputs| inputs.directory_aliases(file));
        for candidate in std::iter::once(file.clone()).chain(aliases) {
            for dir in candidate
                .ancestors()
                .skip(1)
                .filter(|dir| dir.ends_with("testdata"))
            {
                if let Some(package) = dir.parent() {
                    inputs
                        .entry(package.to_path_buf())
                        .or_insert_with(std::collections::BTreeSet::new)
                        .insert(file);
                }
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
