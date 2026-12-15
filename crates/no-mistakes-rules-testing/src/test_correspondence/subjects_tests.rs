use super::*;
use crate::test_correspondence::{Language, Layout, Options};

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

fn subjects(projects: &[(&str, bool)], references: &[(&str, &str)]) -> Vec<(PathBuf, PathBuf)> {
    let mut found: Vec<_> = dotnet_project_subjects(
        &projects
            .iter()
            .map(|(path, test)| (PathBuf::from(path), *test))
            .collect::<Vec<_>>(),
        |test| {
            let test = test.to_path_buf();
            references
                .iter()
                .filter_map(move |(from, to)| (Path::new(from) == test).then_some(Path::new(to)))
        },
    )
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
    let options = Options {
        language: Language::Python,
        ..Default::default()
    };
    let layout = Layout::new(&options);
    let package = Path::new("/checkout/tests/work");
    let production = package.join("src/acme/__init__.py");
    assert!(layout.handles(&production));
    assert!(!layout.is_test_support(&production, package, None));
    assert!(layout.is_test_support(&package.join("tests/acme/__init__.py"), package, None));
    assert!(!layout.handles(&package.join("tests/conftest.py")));
}
