use super::{normalize_matcher_patterns, resolve_setup_file, Path};
#[test]
fn resolve_setup_file_accepts_exact_root_dir_token() {
    let base = Path::new("/repo/config");
    assert_eq!(resolve_setup_file(base, "<rootDir>"), base);
}

#[test]
fn matcher_patterns_are_normalized_to_repo_relative_paths() {
    let root = Path::new("/repo");
    let base = Path::new("/repo/packages/app");
    assert_eq!(
        normalize_matcher_patterns(
            root,
            base,
            vec![
                "./tests/**/*.test.ts".to_string(),
                "<rootDir>/src/**/*.spec.ts".to_string(),
                "<rootDir>".to_string(),
                "**/*.test.ts".to_string(),
            ],
        ),
        vec![
            "packages/app/tests/**/*.test.ts",
            "packages/app/src/**/*.spec.ts",
            "packages/app",
            "**/*.test.ts",
        ]
    );
}

#[test]
fn matcher_patterns_keep_a_bracket_config_folder_literal() {
    let patterns = [
        "./*.test.ts",
        "<rootDir>/src/[ab].spec.ts",
        "<rootDir>/../lib/*.ts",
        "<rootDir>",
    ];
    assert_eq!(
        normalize_matcher_patterns(
            Path::new("/repo"),
            Path::new("/repo/apps/[tenant]"),
            patterns.map(str::to_string).to_vec(),
        ),
        [
            "apps/[[]tenant[]]/*.test.ts",
            "apps/[[]tenant[]]/src/[ab].spec.ts",
            "apps/lib/*.ts",
            "apps/[[]tenant[]]",
        ]
    );
}
