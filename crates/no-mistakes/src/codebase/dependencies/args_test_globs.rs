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
    const DOTNET: &[&str] = &["**/Tests/**/*.cs", "**/*.Tests/**/*.cs", "**/*Tests/**/*.cs"];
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

/// Whether a slash-separated repository-relative path is library code of its
/// owning Dart or Elixir package: inside the `lib/` directory directly under
/// the package root. The owning package is the longest configured package or
/// app root containing the file, or else the nearest ancestor directory with
/// a `pubspec.yaml` or `mix.exs` (`manifest_dirs`, repository-relative).
pub(crate) fn in_owning_package_lib(
    rel: &str,
    configured_roots: &[String],
    manifest_dirs: &std::collections::BTreeSet<String>,
) -> bool {
    let configured = configured_roots
        .iter()
        .map(|root| root.trim_end_matches('/'))
        .map(|root| if root == "." { "" } else { root });
    let manifests = manifest_dirs.iter().map(|dir| dir.as_str());
    let mut base_len: Option<usize> = None;
    for root in configured.chain(manifests) {
        let len = if root.is_empty() {
            Some(0)
        } else if rel.starts_with(&format!("{root}/")) {
            Some(root.len() + 1)
        } else {
            None
        };
        if let Some(len) = len {
            if base_len.is_none_or(|best| len > best) {
                base_len = Some(len);
            }
        }
    }
    let Some(base) = base_len else {
        return false;
    };
    rel[base..].starts_with("lib/")
}

/// Repository-relative directories containing a package manifest, built from
/// the visible file inventory.
pub(crate) fn package_manifest_dirs(
    root: &std::path::Path,
    files: &[std::path::PathBuf],
    manifest_names: &[&str],
) -> std::collections::BTreeSet<String> {
    files
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| manifest_names.contains(&name))
        })
        .filter_map(|path| {
            let dir = path.parent()?;
            Some(crate::codebase::ts_source::relative_slash_path(root, dir))
        })
        .collect()
}

/// Whether a `*_test.dart` path is proven not to be a runnable suite: it is
/// library code of its owning package and its source declares no top-level
/// `main`. `None` source — the file could not be read or decoded — is not
/// proof, so the file stays in the plan: a missed test is worse than an
/// extra one.
pub(crate) fn dart_proven_non_suite(
    rel: &str,
    configured_roots: &[String],
    manifest_dirs: &std::collections::BTreeSet<String>,
    source: Option<&str>,
) -> bool {
    in_owning_package_lib(rel, configured_roots, manifest_dirs)
        && source.is_some_and(|source| {
            !crate::codebase::lang_frontends::declares_top_level_main(source)
        })
}

#[cfg(test)]
mod owning_package_tests {
    use std::collections::BTreeSet;

    fn manifests(dirs: &[&str]) -> BTreeSet<String> {
        dirs.iter().map(|dir| dir.to_string()).collect()
    }

    #[test]
    fn configured_root_owns_its_top_level_lib() {
        let roots = vec!["packages/app".to_string()];
        assert!(super::in_owning_package_lib(
            "packages/app/lib/x_test.dart",
            &roots,
            &BTreeSet::new()
        ));
        // Anything under the package's top-level lib/ is library code, however
        // deep; the main check decides whether it is a suite anyway.
        assert!(super::in_owning_package_lib(
            "packages/app/lib/src/x_test.dart",
            &roots,
            &BTreeSet::new()
        ));
        assert!(!super::in_owning_package_lib(
            "packages/app/test/x_test.dart",
            &roots,
            &BTreeSet::new()
        ));
    }

    #[test]
    fn lib_in_a_root_segment_is_not_the_package_lib() {
        let roots = vec!["lib/my_app".to_string()];
        assert!(!super::in_owning_package_lib(
            "lib/my_app/test/value_test.dart",
            &roots,
            &BTreeSet::new()
        ));
        assert!(super::in_owning_package_lib(
            "lib/my_app/lib/value_test.dart",
            &roots,
            &BTreeSet::new()
        ));
    }

    #[test]
    fn nearest_manifest_owns_when_unconfigured() {
        let dirs = manifests(&["test/sample_test", "packages/app"]);
        assert!(super::in_owning_package_lib(
            "test/sample_test/lib/x_test.dart",
            &[],
            &dirs
        ));
        assert!(!super::in_owning_package_lib(
            "test/sample_test/test/x_test.dart",
            &[],
            &dirs
        ));
    }

    #[test]
    fn longest_root_wins_over_shorter_manifest() {
        // With only the shallow configured root the file is not in its
        // top-level lib/; the nearer manifest owns the package, so it is.
        let roots = vec!["packages".to_string()];
        let dirs = manifests(&["packages/app"]);
        assert!(!super::in_owning_package_lib(
            "packages/app/lib/x_test.dart",
            &roots,
            &BTreeSet::new()
        ));
        assert!(super::in_owning_package_lib(
            "packages/app/lib/x_test.dart",
            &roots,
            &dirs
        ));
    }

    #[test]
    fn proven_non_suite_needs_lib_and_no_main() {
        let roots = vec![".".to_string()];
        let no_main = Some("class Value {}\n");
        let with_main = Some("void main() {}\n");
        assert!(super::dart_proven_non_suite(
            "lib/x_test.dart",
            &roots,
            &BTreeSet::new(),
            no_main
        ));
        assert!(!super::dart_proven_non_suite(
            "lib/x_test.dart",
            &roots,
            &BTreeSet::new(),
            with_main
        ));
        // An unreadable file is not proof: it stays in the plan.
        assert!(!super::dart_proven_non_suite(
            "lib/x_test.dart",
            &roots,
            &BTreeSet::new(),
            None
        ));
        assert!(!super::dart_proven_non_suite(
            "test/x_test.dart",
            &roots,
            &BTreeSet::new(),
            no_main
        ));
    }
}
