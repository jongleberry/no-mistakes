/// Whether the deleted `rel` is a test helper: a file whose name no runner collects.
///
/// The folder says nothing here. An existing file in a test folder is traced to the
/// tests that use it, but a deleted one only has its name left, and a test can still
/// use it.
pub(super) fn is_deleted_helper(
    framework: TestFramework,
    config: &NoMistakesConfig,
    rel: &str,
) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let helper = match framework {
        TestFramework::Python => name.ends_with(".py") && !is_python_test_name(name),
        TestFramework::Php => name.ends_with(".php") && !name.ends_with("Test.php"),
        TestFramework::Java => name.ends_with(".java") && !is_junit_name(name, ".java"),
        TestFramework::Kotlin => name.ends_with(".kt") && !is_junit_name(name, ".kt"),
        // A script outside `test/`, such as `config/config.exs`, is no helper.
        TestFramework::Elixir => is_elixir_test(rel) && !name.ends_with("_test.exs"),
        TestFramework::Dart => {
            name.ends_with(".dart")
                && !name.ends_with("_test.dart")
                && !name.ends_with("_test.mocks.dart")
        }
        _ => false,
    };
    helper && under_roots(rel, configured_roots(framework, config))
}

/// The helpers deleted from a test folder that a test outside the plan can still use.
///
/// The fallback for such a helper runs the tests of its own package, up to the limit.
/// A test of another package can use it too, and nothing links the two once the
/// helper is gone. So only a plan with every test in scope, and with tests of every
/// configured package, accounts for it.
pub(in crate::tests) fn unsettled_deleted_helpers(
    args: &crate::tests::PlanArgs,
    framework: TestFramework,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    selected: &[crate::tests::SelectedTest],
) -> anyhow::Result<HashSet<String>> {
    let (root, config) = (&prepared.root, &prepared.config);
    let helpers: HashSet<String> = prepared
        .collected
        .deleted
        .iter()
        .map(|path| relative_path(root, path))
        .filter(|rel| {
            let rel = slash_path(rel);
            in_test_folder(framework, &rel) && is_deleted_helper(framework, config, &rel)
        })
        .collect();
    if helpers.is_empty() {
        return Ok(helpers);
    }
    let files: HashSet<&str> = selected.iter().map(|test| &*test.test_file).collect();
    let packages: HashSet<String> = selected
        .iter()
        .flat_map(|test| &test.targets)
        .filter_map(|target| target.config.as_deref().map(normalize_root))
        .collect();
    let mut roots = configured_roots(framework, config).iter();
    let settled = roots.all(|entry| packages.contains(&normalize_root(entry)))
        && super::discover_framework_tests_from_prepared(args, framework, prepared)?
            .tests
            .iter()
            .all(|test| files.contains(&*relative_path(root, test)));
    Ok(if settled { HashSet::new() } else { helpers })
}

fn in_test_folder(framework: TestFramework, rel: &str) -> bool {
    let folder = match framework {
        TestFramework::Java | TestFramework::Kotlin => "src/test/",
        TestFramework::Elixir | TestFramework::Dart => "test/",
        _ => "tests/",
    };
    rel.starts_with(folder) || rel.contains(&format!("/{folder}"))
}

fn is_junit_name(name: &str, extension: &str) -> bool {
    name.strip_suffix(extension).is_some_and(|class| {
        ["Test", "Tests", "IT"]
            .iter()
            .any(|suffix| class.ends_with(suffix))
    })
}
