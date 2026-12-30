use super::{fixture, plan, run, selected_files, stdout};
use serde_json::Value;

#[test]
fn rails_prefix_discovery_respects_runner_ownership() {
    let root = fixture("minitest-prefix");
    let ruby = vec![
        "ruby",
        "-Ilib",
        "-Itest",
        "-e",
        "ARGV.shift(ARGV.length).each { |path| require File.expand_path(path) }",
        "--",
    ];
    for (changed, command) in [
        ("test/unit/test_nested.rb", ruby.clone()),
        ("test/example_test.rb", ruby),
        ("spec/test_example_spec.rb", vec!["rspec"]),
        ("test/test_example_spec.rb", vec!["rspec"]),
        ("web/test/example_test.rb", vec!["bin/rails", "test"]),
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(selected_files(&result), [changed], "{result}");
        let targets = result["selected_tests"][0]["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 1, "{result}");
        assert_eq!(targets[0]["base_command"], serde_json::json!(command));
        assert_eq!(targets[0]["runner_args"], serde_json::json!([changed]));
    }
    for (changed, expected) in [
        ("test/test_helper.rb", ["test/unit/test_nested.rb"]),
        ("web/test/test_ignored.rb", ["web/test/example_test.rb"]),
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(selected_files(&result), expected, "{result}");
    }
    let support = plan("rails", &root, "lib/test_support.rb");
    assert!(
        !selected_files(&support).contains(&"lib/test_support.rb"),
        "{support}"
    );
}

#[test]
fn rails_prefix_change_selects_standalone_minitest() {
    let result = plan("rails", &fixture("minitest-only"), "test/test_example.rb");
    assert_eq!(selected_files(&result), ["test/test_example.rb"]);
    assert_eq!(result["fallback_triggered"], false);
    assert_eq!(result["warnings"], serde_json::json!([]));
}

fn json_query(args: &[&str]) -> Value {
    let output = run(args);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn rails_test_helper_traces_requiring_tests_across_queries() {
    let rails_root = fixture("rails-test-plan");
    let rails_arg = rails_root.to_str().unwrap();
    for args in [
        &[
            "tests",
            "impact",
            "test/test_helper.rb",
            "--root",
            rails_arg,
            "--json",
        ][..],
        &[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            "--root",
            rails_arg,
            "--changed-file",
            "test/test_helper.rb",
            "--json",
        ][..],
        &[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            "--root",
            rails_arg,
            "--entrypoint",
            "test/test_helper.rb",
            "--json",
        ][..],
    ] {
        let result = json_query(args);
        assert_eq!(
            selected_files(&result),
            ["test/models/user_test.rb"],
            "{args:?}: {result}"
        );
    }
    let rails_plan = plan("rails", &rails_root, "test/test_helper.rb");
    assert_eq!(
        selected_files(&rails_plan),
        ["test/models/user_test.rb"],
        "{rails_plan}"
    );

    let mixed_root = fixture("minitest-prefix");
    let mixed_arg = mixed_root.to_str().unwrap();
    for (args, expected) in [
        (
            &[
                "tests",
                "impact",
                "test/test_helper.rb",
                "--root",
                mixed_arg,
                "--json",
            ][..],
            ["test/unit/test_nested.rb"],
        ),
        (
            &[
                "tests",
                "impact",
                "web/test/test_ignored.rb",
                "--root",
                mixed_arg,
                "--json",
            ][..],
            ["web/test/example_test.rb"],
        ),
        (
            &[
                "tests",
                "impact",
                "test/unit/test_nested.rb",
                "--root",
                mixed_arg,
                "--json",
            ][..],
            ["test/unit/test_nested.rb"],
        ),
        (
            &[
                "tests",
                "plan",
                "--full-suite-threshold=off",
                "--root",
                mixed_arg,
                "--changed-file",
                "test/test_helper.rb",
                "--json",
            ][..],
            ["test/unit/test_nested.rb"],
        ),
        (
            &[
                "tests",
                "plan",
                "--full-suite-threshold=off",
                "--root",
                mixed_arg,
                "--changed-file",
                "web/test/test_ignored.rb",
                "--json",
            ][..],
            ["web/test/example_test.rb"],
        ),
    ] {
        let result = json_query(args);
        assert_eq!(selected_files(&result), expected, "{args:?}: {result}");
    }
}

#[test]
fn minitest_suite_agrees_across_checks_impact_and_plan() {
    let root = fixture("minitest-cross");
    let mut config = no_mistakes::config::v2::NoMistakesConfig::default();
    config.tests.rails.apps = vec![".".to_owned()];
    let filter =
        no_mistakes::codebase::testing_analysis::test_filter::TestFileFilter::new(&root, &config);
    let test = "test/test_helpers/test_session.rb";
    for (file, is_test) in [
        ("test/test_helpers/session_test_helper.rb", false),
        (test, true),
    ] {
        assert_eq!(filter.is_match_rel(file), is_test, "{file}");
        let impact = json_query(&[
            "tests",
            "impact",
            file,
            "--root",
            root.to_str().unwrap(),
            "--json",
        ]);
        let report = plan("rails", &root, file);
        let expected = is_test.then_some(file).into_iter().collect::<Vec<_>>();
        assert_eq!(selected_files(&impact), expected, "{impact}");
        // A helper change falls back to the suite, which contains only the real test.
        assert_eq!(selected_files(&report), [test], "{report}");
        let command = &report["selected_tests"][0]["targets"][0]["base_command"];
        assert_eq!(command[0], "ruby", "{report}");
        assert_eq!(command[1], "-Ilib", "{report}");
        assert_eq!(command[2], "-Itest", "{report}");
    }
}

#[test]
fn minitest_load_paths_follow_the_owning_suite() {
    let root = fixture("minitest-load-paths");
    for (layout, base, file) in [
        ("engine", "test/engine", "test_sum.rb"),
        ("named-test", "test", "test_sum.rb"),
        ("repository", "gems/foo", "test_sum.rb"),
        ("dot-gem", "gem", "sum_test.rb"),
        ("test-root", "gem", "sum_test.rb"),
        ("inside-test", "gem", "unit/sum_test.rb"),
    ] {
        let changed = format!("{base}/test/{file}");
        let result = plan("rails", &root.join(layout), &changed);
        assert_eq!(selected_files(&result), [changed.as_str()], "{result}");
        let command = &result["selected_tests"][0]["targets"][0]["base_command"];
        assert_eq!(command[0], "ruby", "{layout}: {result}");
        assert_eq!(command[1], format!("-I{base}/lib"), "{result}");
        assert_eq!(command[2], format!("-I{base}/test"), "{result}");
    }
}

#[test]
fn ruby_autoload_keeps_indirect_callers_alongside_direct_tests() {
    let root = fixture("ruby-autoload");
    let result = plan("rails", &root, "lib/parcel/rate.rb");
    assert_eq!(
        selected_files(&result),
        ["test/quote_test.rb", "test/rate_test.rb"]
    );
    let other = plan("rails", &root, "lib/parcel/other.rb");
    assert_eq!(selected_files(&other), ["test/other_test.rb"]);
}

#[test]
fn ruby_active_support_autoload_keeps_callers_for_direct_and_eager_loads() {
    let root = fixture("ruby-active-autoload");
    for changed in [
        "lib/parcel/pricing/rate.rb",
        "lib/parcel/pricing/tax.rb",
        "lib/parcel/pricing/v2_api.rb",
    ] {
        let result = plan("rails", &root, changed);
        assert!(
            selected_files(&result).contains(&"test/total_test.rb"),
            "{result}"
        );
        assert_eq!(result["fallback_triggered"], false, "{result}");
    }
    let unrelated = plan("rails", &root, "lib/parcel/pricing/discount.rb");
    assert_eq!(selected_files(&unrelated), ["test/discount_test.rb"]);
}

#[test]
fn rails_resolves_numbered_constants_in_concerns_and_app_roots() {
    let root = fixture("rails-numbered-constants");
    for changed in [
        "app/models/concerns/api/v2_api.rb",
        "app/services/report_2025.rb",
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(selected_files(&result), ["test/report_test.rb"], "{result}");
        assert_eq!(result["fallback_triggered"], false, "{result}");
    }
    for changed in [
        "app/models/api/v2api.rb",
        "second/app/services/report_2025.rb",
    ] {
        let result = plan("rails", &root, changed);
        assert!(
            !selected_files(&result).contains(&"test/report_test.rb"),
            "{result}"
        );
    }
}
