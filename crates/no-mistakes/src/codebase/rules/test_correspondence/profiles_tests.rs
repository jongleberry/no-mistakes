use super::*;
use crate::codebase::dependencies::graph::test_support::from_typed_maps;

const LANGUAGES: [Language; 12] = [
    Language::Rust,
    Language::TypeScript,
    Language::Python,
    Language::Go,
    Language::Ruby,
    Language::Php,
    Language::Java,
    Language::Kotlin,
    Language::Elixir,
    Language::Dart,
    Language::Swift,
    Language::Csharp,
];

fn dotnet_graph(projects: &[(&str, bool)], references: &[(&str, &str)]) -> DepGraph {
    let mut forward = FxHashMap::default();
    for (from, to) in references {
        forward
            .entry(NodeId::file(PathBuf::from(from)))
            .or_insert_with(Vec::new)
            .push((
                NodeId::file(PathBuf::from(to)),
                EdgeKind::DotnetProjectDependency,
            ));
    }
    let mut graph = from_typed_maps(PathBuf::from("/repo"), forward, FxHashMap::default());
    graph.dotnet_configured_projects = projects
        .iter()
        .map(|(path, test)| (PathBuf::from(path), *test))
        .collect();
    graph
}

fn subjects(projects: &[(&str, bool)], references: &[(&str, &str)]) -> Vec<(PathBuf, PathBuf)> {
    let mut found: Vec<_> = dotnet_project_subjects(&dotnet_graph(projects, references))
        .into_iter()
        .collect();
    found.sort();
    found
}

#[test]
fn every_language_names_itself_and_its_roots_key() {
    let names: Vec<_> = LANGUAGES.iter().map(|language| language.name()).collect();
    assert_eq!(names.len(), 12);
    assert!(names.contains(&"rust") && names.contains(&"typescript"));
    assert_eq!(Language::Rust.roots_key(), "");
    assert_eq!(Language::TypeScript.roots_key(), "");
    assert!(Language::Python.roots_key().starts_with("tests."));
    assert!(Language::Python.bootstrap_files().contains(&"conftest.py"));
    assert!(Language::Rust.bootstrap_files().is_empty());
}

#[test]
fn package_roots_cover_every_language() {
    let graph = dotnet_graph(&[("/repo/app/App.csproj", false)], &[]);
    let config = NoMistakesConfig::default();
    for language in LANGUAGES {
        let roots = package_roots(language, Path::new("/repo"), &config, &graph);
        let expected = usize::from(language == Language::Csharp);
        assert_eq!(roots.len(), expected, "{}", language.name());
    }
    let mut manifest = NoMistakesConfig::default();
    manifest.tests.dotnet.solutions = vec!["Root.sln".to_owned()];
    manifest.tests.python.packages = vec!["pkg".to_owned()];
    assert_eq!(
        package_roots(Language::Csharp, Path::new("/repo"), &manifest, &graph).len(),
        2
    );
    assert_eq!(
        package_roots(Language::Python, Path::new("/repo"), &manifest, &graph),
        vec![PathBuf::from("/repo/pkg")]
    );
}

#[test]
fn dotnet_subjects_follow_single_and_named_references() {
    let single = subjects(
        &[("/r/t/Lib.Tests.csproj", true), ("/r/s/Lib.csproj", false)],
        &[("/r/t/Lib.Tests.csproj", "/r/s/Lib.csproj")],
    );
    assert_eq!(single, vec![(PathBuf::from("/r/t"), PathBuf::from("/r/s"))]);

    let projects = [
        ("/r/t/Lib.Tests.csproj", true),
        ("/r/a/Lib.csproj", false),
        ("/r/b/Other.csproj", false),
    ];
    let named = subjects(
        &projects,
        &[
            ("/r/t/Lib.Tests.csproj", "/r/b/Other.csproj"),
            ("/r/t/Lib.Tests.csproj", "/r/a/Lib.csproj"),
        ],
    );
    assert_eq!(named, vec![(PathBuf::from("/r/t"), PathBuf::from("/r/a"))]);
}

#[test]
fn dotnet_subjects_skip_unresolvable_projects() {
    let unreferenced = subjects(&[("/r/t/Lib.Tests.csproj", true)], &[]);
    assert!(unreferenced.is_empty());

    let plain_source = subjects(
        &[("/r/s/Lib.csproj", false), ("/r/a/A.csproj", false)],
        &[("/r/s/Lib.csproj", "/r/a/A.csproj")],
    );
    assert!(plain_source.is_empty());

    let no_stem = subjects(
        &[
            ("/r/t/Spec.csproj", true),
            ("/r/a/A.csproj", false),
            ("/r/b/B.csproj", false),
        ],
        &[
            ("/r/t/Spec.csproj", "/r/a/A.csproj"),
            ("/r/t/Spec.csproj", "/r/b/B.csproj"),
        ],
    );
    assert!(no_stem.is_empty());

    let unmatched = subjects(
        &[
            ("/r/t/Lib.Tests.csproj", true),
            ("/r/a/A.csproj", false),
            ("/r/b/B.csproj", false),
        ],
        &[
            ("/r/t/Lib.Tests.csproj", "/r/a/A.csproj"),
            ("/r/t/Lib.Tests.csproj", "/r/b/B.csproj"),
        ],
    );
    assert!(unmatched.is_empty());

    let ambiguous = subjects(
        &[
            ("/r/t/Lib.Tests.csproj", true),
            ("/r/a/Lib.csproj", false),
            ("/r/b/Lib.csproj", false),
        ],
        &[
            ("/r/t/Lib.Tests.csproj", "/r/a/Lib.csproj"),
            ("/r/t/Lib.Tests.csproj", "/r/b/Lib.csproj"),
        ],
    );
    assert!(ambiguous.is_empty());
}

#[test]
fn python_init_files_are_bootstrap_only_inside_test_directories() {
    let options = no_mistakes_rules_testing::test_correspondence::Options {
        language: Language::Python,
        ..Default::default()
    };
    let layout = no_mistakes_rules_testing::test_correspondence::Layout::new(&options);
    let package = Path::new("/checkout/tests/work");
    let production = package.join("src/acme/__init__.py");
    assert!(layout.handles(&production));
    assert!(!layout.is_test_support(&production, package, None));
    assert!(layout.is_test_support(&package.join("tests/acme/__init__.py"), package, None));
    assert!(!layout.handles(&package.join("tests/conftest.py")));
}

#[test]
fn csharp_namespace_imports_do_not_prove_subject_use() {
    let edges = frontend_edges(Language::Csharp).unwrap();
    assert!(edges.contains(&EdgeKind::DotnetReference));
    assert!(!edges.contains(&EdgeKind::DotnetUsing));
}
