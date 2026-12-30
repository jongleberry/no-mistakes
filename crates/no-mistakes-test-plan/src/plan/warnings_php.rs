use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
use no_mistakes_core::tests::configured_plan::{
    compile_globset, environment::configured_environment,
};
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::TestFramework;
use std::collections::HashSet;

pub(super) fn php_test_data(
    prepared: &PreparedTestPlanRequest,
) -> anyhow::Result<impl Fn(&str) -> anyhow::Result<bool> + '_> {
    let php = &prepared.config.tests.php;
    // PHP also discovers *Test.php beside production code. A sibling data
    // file may be read dynamically, but proximity cannot identify its reader.
    let test_dirs: HashSet<_> = prepared
        .discover_tests(TestFramework::Php)?
        .tests
        .iter()
        .filter_map(|test| test.parent().map(ToOwned::to_owned))
        .collect();
    let roots =
        no_mistakes_core::codebase::lang_frontends::configured_roots(&prepared.root, &php.apps);
    let env = configured_environment(prepared.args(), TestFramework::Php, &prepared.config)?;
    let include = compile_globset(&env.include)?;
    Ok(move |file: &str| {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(&prepared.root, file);
        let in_tests = roots
            .iter()
            .filter_map(|root| path.strip_prefix(root).ok())
            .any(|relative| {
                relative
                    .components()
                    .any(|part| part.as_os_str() == "tests")
            });
        if !in_tests
            && !path.parent().is_some_and(|dir| test_dirs.contains(dir))
            && !include.as_ref().is_some_and(|set| set.is_match(file))
        {
            return Ok(false);
        }
        if !php
            .framework
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("symfony"))
            || !file.ends_with(".yaml") && !file.ends_with(".yml")
        {
            return Ok(true);
        }
        // A service import can point into the test tree. Only the container
        // loader adds PHP use edges between YAML files, even for nested imports.
        let imported = prepared
            .graph()?
            .dependents_of_node(&NodeId::file(&path))
            .into_iter()
            .flatten()
            .any(|(reader, kind)| {
                *kind == EdgeKind::PhpUse
                    && reader.as_file().is_some_and(|source| {
                        matches!(
                            source.extension().and_then(|ext| ext.to_str()),
                            Some("yaml" | "yml")
                        )
                    })
            });
        Ok(!imported
            && !roots.iter().any(|root| {
                let config = no_mistakes_invocation::RepoPath::resolve_os_path(root, "config");
                path.parent() == Some(config.as_path())
                    && matches!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some(
                            "services.yaml"
                                | "services.yml"
                                | "services_test.yaml"
                                | "services_test.yml"
                        )
                    )
            }))
    })
}
