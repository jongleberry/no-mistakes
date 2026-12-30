use super::{copy_dir_all, fixture_dir, report, symlink};
use std::path::Path;

fn selected_names(plan: &serde_json::Value) -> Vec<String> {
    let mut names: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["test_file"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[derive(Clone, Copy)]
enum LinkTopology {
    OneLink,
    TwoNestedLinks,
    WithCycle,
}

fn wire_links(
    root: &Path,
    link_rel: &str,
    mid_target: &str,
    final_target: &str,
    topo: LinkTopology,
) {
    match topo {
        LinkTopology::OneLink => {
            symlink(final_target, root.join(link_rel)).unwrap();
        }
        LinkTopology::TwoNestedLinks => {
            symlink(mid_target, root.join(link_rel)).unwrap();
            let mid_rel = mid_target.trim_start_matches("../");
            symlink(
                format!("../{final_target}").trim_start_matches("../../"),
                root.join(mid_rel).join("sub"),
            )
            .unwrap();
        }
        LinkTopology::WithCycle => {
            symlink(final_target, root.join(link_rel)).unwrap();
            symlink(".", root.join("loop0")).unwrap();
            symlink(".", root.join("loop1")).unwrap();
        }
    }
}

#[test]
fn table_driven_changed_file_classifiers_follow_nested_links_and_cycles() {
    struct Case {
        name: &'static str,
        fixture: &'static str,
        framework: &'static str,
        extra_args: &'static [&'static str],
        changed: &'static str,
        link: &'static str,
        mid: &'static str,
        target: &'static str,
        nested_target: &'static str,
        expected: &'static [&'static str],
    }
    let cases = [
        Case {
            name: "go_testdata",
            fixture: "linked-target/go-testdata",
            framework: "go",
            extra_args: &[],
            changed: "shared/fixtures/x.json",
            link: "pkg/testdata",
            mid: "../mid",
            target: "../shared/fixtures",
            nested_target: "../shared/fixtures",
            expected: &["pkg/a_test.go"],
        },
        Case {
            name: "cargo_fixtures",
            fixture: "linked-target/cargo-fixtures",
            framework: "cargo",
            extra_args: &[],
            changed: "shared_data/sample.json",
            link: "crates/app/fixtures",
            mid: "../../mid",
            target: "../../shared_data",
            nested_target: "../shared_data",
            expected: &["crates/app/tests/app_test.rs"],
        },
        Case {
            name: "global_config_proxy",
            fixture: "linked-target/linked-proxy",
            framework: "vitest",
            extra_args: &["--environment", "ci"],
            changed: "shared_src/proxy.ts",
            link: "src",
            mid: "mid/sub",
            target: "shared_src",
            nested_target: "../shared_src",
            expected: &["app.test.ts"],
        },
        Case {
            name: "native_fallback_python",
            fixture: "linked-target/untraced-fallback",
            framework: "python",
            extra_args: &[],
            changed: "shared/plugin.py",
            link: "services/api/shared",
            mid: "../../mid",
            target: "../../shared",
            nested_target: "../shared",
            expected: &["services/api/test_api.py"],
        },
    ];
    for case in cases {
        for topo in [
            LinkTopology::OneLink,
            LinkTopology::TwoNestedLinks,
            LinkTopology::WithCycle,
        ] {
            let dir = tempfile::tempdir().unwrap();
            copy_dir_all(&fixture_dir(case.fixture), dir.path());
            match topo {
                LinkTopology::TwoNestedLinks if case.name == "global_config_proxy" => {
                    symlink("mid/sub", dir.path().join(case.link)).unwrap();
                    symlink(case.nested_target, dir.path().join("mid/sub")).unwrap();
                }
                LinkTopology::TwoNestedLinks => {
                    symlink(case.mid, dir.path().join(case.link)).unwrap();
                    symlink(case.nested_target, dir.path().join("mid/sub")).unwrap();
                }
                _ => wire_links(dir.path(), case.link, case.mid, case.target, topo),
            }
            let mut args = vec![
                "tests",
                "plan",
                case.framework,
                "--full-suite-threshold",
                "off",
            ];
            args.extend_from_slice(case.extra_args);
            let plan = report(dir.path(), &args, &["--changed-file", case.changed]);
            assert_eq!(
                plan["changed_files"],
                serde_json::json!([case.changed]),
                "{}: {plan}",
                case.name
            );
            assert_eq!(
                selected_names(&plan),
                case.expected,
                "{}: {plan}",
                case.name
            );
        }
    }
}

#[test]
fn cargo_linked_build_input_also_read_by_test_still_triggers_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/cargo-rebuild"), dir.path());
    symlink("../../shared_data", dir.path().join("crates/app/data")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--changed-file", "shared_data/schema.sql"],
    );
    assert_eq!(
        selected_names(&plan),
        vec!["crates/app/tests/app_test.rs"],
        "{plan}"
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
}

#[test]
fn ruby_own_app_hit_does_not_link_other_app_linked_file() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-own-app"), dir.path());
    symlink("../../shared", dir.path().join("apps/b/alias")).unwrap();
    symlink("../../shared/price.rb", dir.path().join("apps/b/price.rb")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.rb"],
    );
    let via_ruby = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| {
            item["test_file"] == "apps/a/test/a_test.rb"
                && item["reasons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["via"] == serde_json::json!(["ruby"]))
        });
    assert!(!via_ruby, "{plan}");
}

#[test]
fn ruby_cross_app_dir_and_file_link_resolves_unique_destination() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-dir-file-link"), dir.path());
    symlink("../../shared", dir.path().join("apps/b/lib")).unwrap();
    symlink("impl.rb", dir.path().join("shared/price.rb")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/impl.rb"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_names(&plan),
        vec!["apps/a/test/a_test.rb"],
        "{plan}"
    );
}

#[test]
fn dart_relative_import_leaving_package_follows_directory_link() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/dart-cross-pkg"), dir.path());
    symlink("shared", dir.path().join("shared_link")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "dart", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.dart"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_names(&plan),
        vec!["pkg_a/test/a_test.dart"],
        "{plan}"
    );
}

#[test]
fn rust_path_module_behind_link_outside_packages_gets_edge() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/rust-outside-pkg"), dir.path());
    symlink("shared", dir.path().join("linked")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.rs"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_names(&plan),
        vec!["crates/app/tests/app_test.rs"],
        "{plan}"
    );
}
