use super::super::{DiscoveredTests, NoMistakesConfig};
use super::*;

fn parse_solution_projects(root: &Path, solution_dir: &Path, source: &str) -> Vec<String> {
    let fake_sln = solution_dir.join("solution.sln");
    no_mistakes_core::codebase::dotnet::parse_solution_projects_for_path(root, &fake_sln, source)
        .unwrap_or_default()
        .into_iter()
        .map(|project| project.project)
        .collect()
}

#[test]
fn parse_solution_projects_normalizes_backslash_parent_segments_on_absolute_entries() {
    let base = Path::new("/repo");
    let source = concat!(
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = ",
        "\"App.Tests\", \"/repo/solutions\\..\\tests\\App.Tests.csproj\", \"{11111111-1111-1111-1111-111111111111}\"\n",
        "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = ",
        "\"Relative.Tests\", \"solutions\\..\\tests\\Relative.Tests.csproj\", \"{22222222-2222-2222-2222-222222222222}\"\n",
    );
    assert_eq!(
        parse_solution_projects(base, base, source),
        vec![
            "tests/App.Tests.csproj".to_string(),
            "tests/Relative.Tests.csproj".to_string(),
        ]
    );
}

#[test]
fn project_fallback_tests_selects_referencing_test_project() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture_rel = manifest_dir
        .join("..")
        .join("..")
        .join("fixtures")
        .join("config")
        .join("full-suite-projects-without-top-level")
        .join("dotnet");
    let base = no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture_rel);
    let mut config = NoMistakesConfig::default();
    config.tests.dotnet.projects.insert(
        "app-tests".to_string(),
        no_mistakes_core::config::v2::schema::DotnetProjectConfig {
            project: "tests/App.Tests/App.Tests.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: true,
        },
    );
    let app_proj = base.join("src").join("App").join("App.csproj");
    let test_proj = base.join("tests/App.Tests/App.Tests.csproj");
    let test_file = base.join("tests/App.Tests/AppTests.cs");
    let visible = vec![app_proj.clone(), test_proj, test_file.clone()];
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![test_file.clone()];
    discovered.targets_by_path = BTreeMap::from([(
        test_file.clone(),
        vec![
            no_mistakes_core::codebase::test_discovery::TestExecutionTarget {
                cwd: None,
                runner: "dotnet".to_string(),
                config: Some("tests/App.Tests/App.Tests.csproj".to_string()),
                workspace: false,
                project: Some("App.Tests".to_string()),
                base_command: vec!["dotnet".to_string(), "test".to_string()],
                runner_args: Vec::new(),
            },
        ],
    )]);

    let projects =
        no_mistakes_core::codebase::dotnet::configured_projects(&base, &config.tests.dotnet);
    let facts = no_mistakes_core::codebase::dotnet::collect_dotnet_facts_with_sources(
        &base, &visible, &projects, None,
    );
    let all_tests = std::slice::from_ref(&test_file);
    assert_eq!(
        project_fallback_tests(
            &base,
            &config,
            &app_proj,
            all_tests,
            &discovered,
            Some(&facts)
        )
        .files,
        all_tests
    );
    assert!(project_fallback_tests(
        &base,
        &NoMistakesConfig::default(),
        &app_proj,
        all_tests,
        &discovered,
        None,
    )
    .files
    .is_empty());
    assert!(project_fallback_tests(
        &base,
        &config,
        &base.join("unrelated.csproj"),
        all_tests,
        &discovered,
        Some(&facts),
    )
    .files
    .is_empty());
}
