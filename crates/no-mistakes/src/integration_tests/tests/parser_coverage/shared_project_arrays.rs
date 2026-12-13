use super::*;
use std::collections::BTreeSet;

#[test]
fn shared_project_array_traversal_keeps_framework_projections_and_safe_fallbacks() {
    let root = fixture("coverage");
    for (framework, file, expected_name, include_suffix) in [
        (
            "playwright",
            "playwright.named-member-projects.ts",
            "pw-named-member-projects",
            "pw-named-member-projects/**/*.spec.ts",
        ),
        (
            "vitest",
            "vitest.public-alias.mts",
            "public-alias",
            "public-alias/**/*.test.ts",
        ),
        (
            "vitest",
            "vitest.named-member-projects.mts",
            "vitest-named-member-projects",
            "vitest-named-member-projects/**/*.test.ts",
        ),
        (
            "playwright",
            "playwright.projects-star-import.ts",
            "pw-projects-star-barrel",
            "pw-projects-star-barrel/**/*.spec.ts",
        ),
        (
            "vitest",
            "vitest.projects-star-import.mts",
            "vitest-projects-star-barrel",
            "vitest-projects-star-barrel/**/*.test.ts",
        ),
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let projects = if framework == "playwright" {
            parse_playwright_fixture(&source, &path, &root)
                .unwrap()
                .into_projects(&root, file)
        } else {
            parse_vitest_fixture(&source, &path, &root).unwrap()
        };
        assert_eq!(projects.len(), 1, "{file}");
        assert_eq!(
            projects[0].policy_name.as_deref(),
            Some(expected_name),
            "{file}"
        );
        assert!(
            projects[0]
                .include
                .iter()
                .any(|glob| glob.ends_with(include_suffix)),
            "{file}: {:?}",
            projects[0].include,
        );
    }

    // Cycles and unreadable imports leave each config's own default project.
    for (framework, file) in [
        ("playwright", "playwright.projects-star-cycle2.ts"),
        ("vitest", "vitest.projects-star-cycle.mts"),
        ("playwright", "playwright.projects-star-unreadable.ts"),
        ("vitest", "vitest.projects-star-unreadable.mts"),
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let projects = if framework == "playwright" {
            parse_playwright_fixture(&source, &path, &root)
                .unwrap()
                .into_projects(&root, file)
        } else {
            parse_vitest_fixture(&source, &path, &root).unwrap()
        };
        assert_eq!(projects.len(), 1, "{file}");
        assert!(projects[0].policy_name.is_none(), "{file}");
    }

    let file = "playwright.projects.ts";
    let path = root.join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let projects = parse_playwright_fixture(&source, &path, &root)
        .unwrap()
        .into_projects(&root, file);
    let names: Vec<_> = projects
        .iter()
        .filter_map(|project| project.policy_name.as_deref())
        .collect();
    let positions: Vec<_> = [
        "imported",
        "imported-spread",
        "factory",
        "wrapped",
        "absolute",
    ]
    .into_iter()
    .map(|name| {
        names
            .iter()
            .position(|candidate| *candidate == name)
            .unwrap()
    })
    .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{names:?}"
    );
}

pub(super) fn coverage_files(prefix: &str, suffix: &str) -> Vec<String> {
    let root = fixture("coverage");
    let mut files: Vec<_> = git_coverage_files(&root)
        .unwrap_or_else(|| walk_coverage_files(&root))
        .into_iter()
        .filter(|name| name.starts_with(prefix) && name.ends_with(suffix))
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no coverage fixtures matching {prefix}*{suffix}"
    );
    files
}

fn git_coverage_files(root: &Path) -> Option<Vec<String>> {
    let mut command = std::process::Command::new("git");
    command
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(["ls-files", "-z", "--cached", "--", "."]);
    let output = crate::invocation::command_output(&mut command).ok()?;
    if !output.status.success() {
        return None;
    }
    Some(
        output
            .stdout
            .split(|byte| *byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| {
                std::str::from_utf8(path)
                    .expect("parser fixture names are UTF-8")
                    .to_owned()
            })
            .collect(),
    )
}

fn walk_coverage_files(root: &Path) -> Vec<String> {
    crate::codebase::ts_source::ignore_walk_builder(root)
        .max_depth(Some(1))
        .build()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            entry.file_type().unwrap().is_file().then(|| {
                entry
                    .file_name()
                    .to_str()
                    .expect("parser fixture names are UTF-8")
                    .to_owned()
            })
        })
        .collect()
}

#[test]
fn coverage_file_fallback_lists_saved_fixtures_without_a_git_index() {
    let copied = crate::test_support::materialize_saved_fixture(&fixture("coverage"));
    let files = walk_coverage_files(copied.path());
    assert!(
        files
            .iter()
            .any(|name| name == "vitest.invalid-project.mts"),
        "source-archive fallback must enumerate tracked parser fixtures"
    );
}

#[test]
fn playwright_config_parser_covers_project_defaults() {
    let root = fixture("coverage");
    let expected_errors = BTreeSet::from(["playwright.invalid.ts"]);
    let unresolved_exports = BTreeSet::from([
        "playwright.call-invalid.ts",
        "playwright.default-identifier-missing.ts",
    ]);
    let mut policy_names = BTreeSet::new();

    for file in coverage_files("playwright.", ".ts") {
        let path = root.join(&file);
        let source = std::fs::read_to_string(&path).unwrap();
        let result = parse_playwright_fixture(&source, &path, &root);
        if expected_errors.contains(file.as_str()) {
            assert!(result.is_err(), "expected {file} to be rejected");
            continue;
        }
        let parsed = result.unwrap_or_else(|error| panic!("{file} should parse: {error:#}"));
        let projects = parsed.into_projects(&root, &file);
        if unresolved_exports.contains(file.as_str()) {
            assert!(
                projects.is_empty(),
                "{file} must not widen an unresolved Playwright export to the repository root"
            );
        }
        for project in projects {
            if let Some(policy_name) = project.policy_name {
                policy_names.insert(policy_name);
            }
        }
    }

    for expected in [
        "absolute",
        "imported",
        "pw-root-call-import",
        "pw-object-call-destructure-body",
        "pw-member-spread-named",
    ] {
        assert!(
            policy_names.contains(expected),
            "missing Playwright policy {expected}"
        );
    }
    assert!(!policy_names.contains("root-spread-missing"));
}

#[test]
fn playwright_directories_reject_only_effective_accessors() {
    let root = fixture("directory-accessors");
    let parse = |file: &str| {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        parse_playwright_fixture(&source, &path, &root)
    };
    for file in [
        "root.ts",
        "project.ts",
        "spread.ts",
        "empty.ts",
        "inherited.ts",
        "opaque.ts",
        "nested-opaque.ts",
    ] {
        let error = parse(file).err().expect(file).to_string();
        assert!(
            error.contains("unsupported method or accessor for testDir"),
            "{error}"
        );
        assert_eq!(
            error.contains("(project mobile)"),
            matches!(file, "project.ts" | "spread.ts")
        );
    }
    for file in ["reassigned.ts", "reassigned-root.ts"] {
        assert!(parse(file)
            .err()
            .expect(file)
            .to_string()
            .contains("testDir"));
    }
    let error = parse("dynamic.ts")
        .err()
        .expect("inherited dynamic testDir");
    assert!(error.to_string().contains("testDir"), "{error}");
    let overridden = parse("dynamic-overridden.ts")
        .unwrap()
        .into_projects(&root, "dynamic-overridden.ts");
    assert_eq!(overridden[0].scope.as_deref(), Some("mobile"));
    let projects = parse("restored.ts")
        .unwrap()
        .into_projects(&root, "restored.ts");
    assert_eq!(
        projects
            .iter()
            .map(|p| p.scope.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["root", "mobile", "desktop"]
    );
}
