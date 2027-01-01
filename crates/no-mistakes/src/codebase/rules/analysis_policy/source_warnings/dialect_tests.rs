use super::warn;
use crate::config::v2::schema::{CheckCommandDef, NoMistakesConfig};
use no_mistakes_impacted_checks::build_globset;

fn command_warnings(excludes: &[&str]) -> Vec<String> {
    let mut config = NoMistakesConfig::default();
    config.checks.commands.push(CheckCommandDef {
        exclude: excludes.iter().map(|&item| item.to_owned()).collect(),
        ..Default::default()
    });
    let mut warnings = Vec::new();
    warn(&config, &mut warnings);
    warnings
}

fn matches_glob(pattern: &str, path: &str) -> bool {
    build_globset(&[pattern.to_owned()])
        .unwrap()
        .unwrap()
        .is_match(path)
}

#[test]
fn dead_command_excludes_warn_once_and_suggest_working_subtree_globs() {
    for (raw, suggested) in [
        ("src/", "src/**"),
        ("**/dist/", "**/dist/**"),
        ("packages/*/dist/", "packages/*/dist/**"),
        ("*/generated/", "*/generated/**"),
        ("{dist,build}/", "{dist,build}/**"),
        ("**/{dist,build}/", "**/{dist,build}/**"),
        ("src/foo?/", "src/foo?/**"),
        ("src/[a-z]/", "src/[a-z]/**"),
        ("src/[*]/", "src/[*]/**"),
        ("src/*foo/", "src/*foo/**"),
        ("dist/./", "dist/**"),
    ] {
        let warnings = command_warnings(&[raw]);
        assert_eq!(
            warnings,
            vec![format!(
                "checks.commands[0].exclude[0]: `{raw}` does not exclude descendants. Use `{suggested}` to exclude the subtree."
            )],
            "{raw}"
        );
    }

    let empty_brace = command_warnings(&["{}/"]);
    assert_eq!(empty_brace.len(), 1);
    assert!(empty_brace[0].contains("does not exclude descendants"), "{empty_brace:?}");

    for (raw, suggested, descendant) in [
        ("**/dist/", "**/dist/**", "dist/app.js"),
        (
            "packages/*/dist/",
            "packages/*/dist/**",
            "packages/web/dist/app.js",
        ),
        ("*/generated/", "*/generated/**", "app/generated/x.ts"),
        ("{dist,build}/", "{dist,build}/**", "build/app.js"),
    ] {
        assert!(!matches_glob(raw, descendant), "{raw} matched {descendant}");
        assert!(
            matches_glob(suggested, descendant),
            "{suggested} missed {descendant}"
        );
    }
}

#[test]
fn brace_command_excludes_with_dead_branch_warn_without_broken_outer_suggestion() {
    for raw in [
        "{dist/**,build}/",
        "{dist/**,build/}",
        "{dist/,build/}",
        "{dist/**/,build/**}",
        "{dist/**/,build}/",
        "{dist/a,dist/}",
        "{dist/**,dist/}",
        "{dist/**,**/}",
        "a/{b/**,c/{d/**,e}}/",
    ] {
        let warnings = command_warnings(&[raw]);
        assert_eq!(
            warnings,
            vec![format!(
                "checks.commands[0].exclude[0]: `{raw}` does not exclude descendants for every branch. End each directory pattern with `/**` to exclude its subtree."
            )],
            "{raw}"
        );
    }

    for (raw, descendant) in [
        ("{dist/**,build}/", "build/app.js"),
        ("{dist/**,build/}", "build/app.js"),
        ("{dist/,build/}", "dist/app.js"),
        ("a/{b/**,c/{d/**,e}}/", "a/c/e/file.ts"),
    ] {
        assert!(!matches_glob(raw, descendant), "{raw} matched {descendant}");
    }
}

#[test]
fn quiet_command_excludes_produce_no_warnings() {
    for raw in [
        "dist/**",
        "src/*",
        "**",
        "{dist/**,build/**}",
        "dist/**/",
        "src/*/",
        "**/",
        "*/",
        "{dist/**,build/**}/",
        "{dist/*,build/**}/",
        "{dist,build}/**/",
        "**/dist/**/",
        "src/foo*/",
        "a/{b/**,c/{d/**,e/*}}/",
        "dist/{**,}/",
        "dist",
        "{dist/**,Makefile}",
        "src/*.ts",
        "/",
        "./",
    ] {
        let warnings = command_warnings(&[raw]);
        assert!(warnings.is_empty(), "{raw}: {warnings:?}");
    }

    for (raw, descendant) in [
        ("dist/**", "dist/app.js"),
        ("src/*", "src/nested/a.ts"),
        ("**", "dist/app.js"),
        ("{dist/**,build/**}", "build/app.js"),
        ("{dist/**,build/**}/", "dist/app.js"),
        ("dist/**/", "dist/app.js"),
        ("src/*/", "src/nested/a.ts"),
        ("**/", "dist/app.js"),
    ] {
        assert!(
            matches_glob(raw, descendant),
            "{raw} missed {descendant}"
        );
    }
}

#[test]
fn bang_precedence_invalid_glob_and_project_scope_warnings_hold() {
    let bang = command_warnings(&["!**/dist/"]);
    assert_eq!(
        bang,
        vec![
            "checks.commands[0].exclude[0]: `!**/dist/` treats `!` literally. Use separate include and exclude patterns."
        ]
    );

    let invalid = command_warnings(&["[dist/"]);
    assert!(invalid.is_empty(), "{invalid:?}");

    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "app".into(),
        crate::config::v2::schema::Project {
            exclude: vec!["src/".into(), "dist/**/".into()],
            ..Default::default()
        },
    );
    let mut warnings = Vec::new();
    warn(&config, &mut warnings);
    assert_eq!(
        warnings,
        vec![
            "projects.app.exclude[0]: `src/` does not exclude descendants. End the pattern with `/**` to exclude the subtree.",
            "projects.app.exclude[1]: `dist/**/` does not exclude descendants. End the pattern with `/**` to exclude the subtree.",
        ]
    );
}
