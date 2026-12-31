#[doc(hidden)]
pub const VITEST_JEST_TEST_GLOBS: &[&str] = &[
    "**/*.test.mts",
    "**/*.spec.mts",
    "**/*.test.ts",
    "**/*.spec.ts",
    "**/*.test.tsx",
    "**/*.spec.tsx",
    "**/*.test.mjs",
    "**/*.spec.mjs",
    "**/*.test.js",
    "**/*.spec.js",
    "**/*.test.jsx",
    "**/*.spec.jsx",
    "**/__tests__/**/*.mts",
    "**/__tests__/**/*.ts",
    "**/__tests__/**/*.tsx",
    "**/__tests__/**/*.mjs",
    "**/__tests__/**/*.js",
    "**/__tests__/**/*.jsx",
];

/// Map a `--test <framework>` value to its corresponding glob patterns.
pub(crate) fn test_globs(framework: &str) -> Vec<String> {
    const PLAYWRIGHT: &[&str] = &[
        "**/tests/e2e/**/*.mts",
        "**/tests/e2e/**/*.ts",
        "**/tests/e2e/**/*.tsx",
        "**/tests/e2e/**/*.mjs",
        "**/tests/e2e/**/*.js",
        "**/tests/e2e/**/*.jsx",
        "**/playwright/**/*.spec.mts",
        "**/playwright/**/*.spec.ts",
        "**/playwright/**/*.spec.tsx",
        "**/playwright/**/*.spec.mjs",
        "**/playwright/**/*.spec.js",
        "**/playwright/**/*.spec.jsx",
    ];
    const CARGO: &[&str] = &["**/tests/**/*.rs", "**/src/**/tests.rs", "src/**/*_test.rs"];
    const DOTNET: &[&str] = &[
        "**/Tests/**/*.cs",
        "**/*.Tests/**/*.cs",
        "**/*Tests/**/*.cs",
    ];
    const SWIFT: &[&str] = &["**/Tests/**/*.swift"];

    match framework {
        "vitest" => globs_to_strings(VITEST_JEST_TEST_GLOBS),
        "jest" => globs_to_strings(VITEST_JEST_TEST_GLOBS),
        "playwright" => globs_to_strings(PLAYWRIGHT),
        "cargo" => globs_to_strings(CARGO),
        "dotnet" => globs_to_strings(DOTNET),
        "swift" => globs_to_strings(SWIFT),
        "python" => globs_to_strings(&[
            "**/test_*.py",
            "**/*_test.py",
            "**/tests.py",
            "**/tests/**/*.py",
        ]),
        "go" => globs_to_strings(&["**/*_test.go"]),
        "rails" => globs_to_strings(&["**/spec/**/*_spec.rb", "**/test/**/*_test.rb"]),
        "php" => globs_to_strings(&["**/*Test.php", "**/tests/**/*.php"]),
        "java" => globs_to_strings(&["**/*Test.java", "**/*Tests.java", "**/*IT.java"]),
        "kotlin" => globs_to_strings(&["**/*Test.kt", "**/*Tests.kt", "**/*IT.kt"]),
        "elixir" => globs_to_strings(&["**/*_test.exs"]),
        "dart" => globs_to_strings(&["**/*_test.dart"]),
        _ => vec![],
    }
}

fn globs_to_strings(globs: &[&str]) -> Vec<String> {
    globs.iter().map(|&s| s.to_string()).collect()
}

/// Normalize once per discovery, using the same package paths as Dart facts.
#[doc(hidden)]
pub fn dart_package_roots(root: &std::path::Path, entries: &[String]) -> Vec<String> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    crate::codebase::lang_frontends::configured_roots(&root, entries)
        .into_iter()
        .map(|path| {
            if path == root {
                ".".to_string()
            } else {
                crate::codebase::ts_source::relative_slash_path(&root, &path)
            }
        })
        .collect()
}

/// The nearest containing Dart package wins across configured roots and
/// visible pubspec.yaml directories, regardless of which supplied the root.
fn in_owning_package_lib(
    rel: &str,
    configured_roots: &[String],
    nearest_manifest: Option<&str>,
) -> bool {
    configured_roots
        .iter()
        .map(String::as_str)
        .chain(nearest_manifest)
        .filter_map(|dir| match dir {
            "" | "." => Some(rel),
            _ => rel.strip_prefix(dir)?.strip_prefix('/'),
        })
        .min_by_key(|rest| rest.len())
        .is_some_and(|rest| rest.starts_with("lib/"))
}

/// Look up ancestors in the session inventory, including nested packages
/// even when a containing directory was configured as a package.
#[doc(hidden)]
pub fn dart_library_without_main(
    root: &std::path::Path,
    rel: &str,
    roots: &[String],
    sources: &crate::codebase::ts_source::SourceStore,
) -> bool {
    use no_mistakes_ts_analysis::source_access::SourceAccess;
    let Ok(relative) =
        no_mistakes_invocation::RepoPath::from_relative_os_path(std::path::Path::new(rel))
    else {
        return false;
    };
    let path = relative.to_os_path(root);
    let manifest = path
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(root))
        .find(|dir| sources.contains_visible_path(&dir.join("pubspec.yaml")) == Some(true))
        .map(|dir| crate::codebase::ts_source::relative_slash_path(root, dir));
    if !in_owning_package_lib(rel, roots, manifest.as_deref()) {
        return false;
    }
    crate::codebase::lang_frontends::source_text::read_frontend_source(&path, sources)
        .is_ok_and(|source| !crate::codebase::lang_frontends::may_supply_main(&source))
}
