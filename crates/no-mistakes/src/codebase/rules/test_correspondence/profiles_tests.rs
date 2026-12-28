use super::*;
use crate::codebase::dependencies::graph::{test_support::from_typed_maps, NodeId};
use crate::fx::FxHashMap;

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
fn csharp_namespace_imports_do_not_prove_subject_use() {
    let edges = frontend_edges(Language::Csharp).unwrap();
    assert!(edges.contains(&EdgeKind::DotnetReference));
    assert!(!edges.contains(&EdgeKind::DotnetUsing));
}
