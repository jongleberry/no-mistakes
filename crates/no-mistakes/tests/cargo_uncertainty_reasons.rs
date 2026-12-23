// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

fn selection(name: &str, args: &[&str]) -> String {
    let root = cargo_workspace_fixture().with_file_name(name);
    let plan = plan_cargo_in(&root, args);
    let reasons: Vec<_> = plan["fallback_reason"]
        .as_str()
        .map(|reason| reason.split("; ").collect())
        .unwrap_or_default();
    serde_json::to_string_pretty(&serde_json::json!({
        "files": selected_files(&plan),
        "reasons": reasons,
    }))
    .unwrap()
}

#[test]
fn a_widened_plan_names_the_condition_and_line() {
    for (key, changed) in [
        ("macro", "upstream_macro/src/macro_def.rs"),
        ("read", "app_read/tests/a.rs"),
        ("include", "app_include/tests/a.rs"),
        ("missing-include", "app_missing/tests/a.rs"),
        ("invoke", "app_invoke/tests/a.rs"),
        ("parse", "upstream_parse/src/parse_failure.rs"),
    ] {
        insta::assert_snapshot!(
            format!("owned-{key}"),
            selection("uncertainty-owned", &["--changed-file", changed])
        );
    }
}

#[test]
fn an_unowned_reader_names_its_line_and_why_the_suite_is_selected() {
    insta::assert_snapshot!(selection(
        "reader-scope",
        &["--changed-file", "app/tests/a.rs", "--config", "dependent.yml"],
    ));
}

// Two packages compile `shared/util.rs`, so neither owns it.
#[test]
fn a_file_several_packages_compile_counts_for_each() {
    for (key, changed) in [("data", "data/values.txt"), ("other", "third/src/lib.rs")] {
        insta::assert_snapshot!(
            format!("shared-{key}"),
            selection("shared-helper", &["--changed-file", changed])
        );
    }
}

// `clean.rs` can be judged and `broken.rs` cannot, so only the packages that
// compile `broken.rs` are added, and only when a configured package runs them.
#[test]
fn a_shared_file_counts_only_when_cargo_cannot_judge_it() {
    for (key, config) in [("broken", &[][..]), ("unconfigured", &["--config", "only-a.yml"])] {
        let mut args = vec!["--changed-file", "data/values.txt"];
        args.extend_from_slice(config);
        insta::assert_snapshot!(
            format!("shared-{key}"),
            selection("shared-kinds", &args)
        );
    }
}
