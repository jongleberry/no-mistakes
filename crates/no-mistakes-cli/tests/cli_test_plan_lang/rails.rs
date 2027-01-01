use super::{fixture, plan, run, selected_files, stdout};
use serde_json::Value;

#[test]
fn rails_short_constant_selects_autoloaded_and_requiring_specs() {
    let root = fixture("rails-zeitwerk");
    for (changed, expected) in [
        (
            "app/models/price.rb",
            vec![
                "spec/lib/direct_spec.rb",
                "spec/models/price_spec.rb",
                "spec/models/value_spec.rb",
            ],
        ),
        (
            "app/models/admin.rb",
            vec![
                "spec/models/admin_spec.rb",
                "spec/models/assignment_spec.rb",
                "spec/models/reopen_spec.rb",
            ],
        ),
        (
            "app/models/admin/price.rb",
            vec![
                "spec/models/admin_spec.rb",
                "spec/models/lexical_spec.rb",
                "spec/models/reopen_spec.rb",
            ],
        ),
        (
            "second/app/models/price.rb",
            vec!["second/spec/price_spec.rb"],
        ),
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(result["fallback_triggered"], false, "{result}");
        assert_eq!(selected_files(&result), expected, "{changed}");
    }
}

fn query(args: &[&str]) -> Value {
    let root = fixture("rails-zeitwerk");
    let flags = ["--root", root.to_str().unwrap(), "--format", "json"];
    let output = run(&[args, &flags].concat());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn rails_short_constant_links_only_the_owning_app_and_namespace() {
    let expected = [
        "app/services/estimate.rb",
        "spec/lib/direct_spec.rb",
        "spec/models/price_spec.rb",
        "spec/models/value_spec.rb",
    ];
    let graph = query(&["dependents", "app/models/price.rb"]);
    let edges = graph["files"].as_array().unwrap();
    let paths: Vec<_> = edges
        .iter()
        .map(|row| row["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, expected);
    assert!(edges.iter().all(|row| row["via"]
        .as_array()
        .unwrap()
        .iter()
        .any(|kind| kind == "ruby-ref")));
    let references = query(&["call-sites", "app/models/price.rb", "Price"]);
    let sites = references["callSites"].as_array().unwrap();
    let files: Vec<_> = sites
        .iter()
        .map(|row| row["file"].as_str().unwrap())
        .collect();
    assert_eq!(files, expected);

    let nested = query(&["call-sites", "app/models/admin/price.rb", "Price"]);
    let sites = nested["callSites"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{sites:?}");
    assert_eq!(sites[0]["file"], "spec/models/lexical_spec.rb");
}

#[test]
fn test_plan_rails_selects_minitest_and_rspec() {
    let root = fixture("rails-test-plan");
    let users = plan("rails", &root, "app/models/user.rb");
    assert_eq!(selected_files(&users), vec!["test/models/user_test.rb"]);
    assert_eq!(
        users["selected_tests"][0]["targets"][0]["base_command"],
        serde_json::json!(["bin/rails", "test"])
    );
    let job = plan("rails", &root, "app/jobs/welcome_job.rb");
    assert_eq!(selected_files(&job), vec!["spec/jobs/welcome_job_spec.rb"]);
    assert_eq!(
        job["selected_tests"][0]["targets"][0]["base_command"],
        serde_json::json!(["rspec"])
    );
}

#[test]
fn rails_qualified_constants_respect_scope_and_autoload_roots() {
    let root = fixture("rails-relative");
    for (changed, expected) in [
        (
            "app/models/admin/billing/price.rb",
            vec![
                "spec/models/class_method_spec.rb",
                "spec/models/relative_spec.rb",
                "spec/models/self_spec.rb",
                "spec/models/singleton_spec.rb",
                "spec/models/spaced_spec.rb",
            ],
        ),
        (
            "app/models/billing.rb",
            vec![
                "spec/models/absolute_spec.rb",
                "spec/models/batch_spec.rb",
                "spec/models/local_spec.rb",
                "spec/models/receipt_spec.rb",
                "spec/models/reopening_spec.rb",
                "spec/models/shared_receipt_spec.rb",
            ],
        ),
        (
            "app/models/billing/price.rb",
            vec!["spec/models/absolute_spec.rb"],
        ),
        (
            "app/models/concerns/admin/billing/priced.rb",
            vec!["spec/models/concern_spec.rb"],
        ),
        (
            "app/models/invoice/taxes/rate.rb",
            vec!["spec/models/regional_spec.rb"],
        ),
        (
            "app/models/billing/taxes/rate.rb",
            vec![
                "spec/models/batch_spec.rb",
                "spec/models/local_spec.rb",
                "spec/models/receipt_spec.rb",
                "spec/models/shared_receipt_spec.rb",
            ],
        ),
        (
            "app/models/zeta/taxes/rate.rb",
            vec!["spec/models/zeta_spec.rb"],
        ),
        (
            "app/models/taxes/rate.rb",
            vec!["spec/models/statement_spec.rb", "spec/models/taxes_spec.rb"],
        ),
        (
            "app/models/shared/taxes/rate.rb",
            vec!["spec/models/shared_spec.rb"],
        ),
        (
            "app/models/admin/receipt/pricing/rate.rb",
            vec!["spec/models/report_spec.rb"],
        ),
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(result["fallback_triggered"], false, "{result}");
        assert_eq!(selected_files(&result), expected, "{changed}");
    }
}

#[test]
fn rails_mixin_lookup_preserves_possible_readers() {
    let fixtures = fixture("rails-mixins");
    for (app, changed, expected) in [
        (
            "conditional",
            "billing/rate",
            vec!["direct", "receipt", "report"],
        ),
        ("conditional", "rate", vec!["receipt", "report"]),
        ("inherited", "parent/billing/rate", vec!["child", "direct"]),
        (
            "family",
            "parent/billing/rate",
            vec!["direct", "grandchild", "sibling"],
        ),
        (
            "family",
            "billing/rate",
            vec!["absolute", "root", "unknown"],
        ),
        (
            "forms",
            "billing/rate",
            vec![
                "argument",
                "billing_rate",
                "branch",
                "choice",
                "evaluated",
                "external",
                "local",
                "modifier",
                "ternary",
            ],
        ),
        (
            "forms",
            "rate",
            vec![
                "argument",
                "branch",
                "callback",
                "choice",
                "evaluated",
                "extended",
                "external",
                "method",
                "modifier",
                "rate",
                "ternary",
            ],
        ),
        ("forms", "other/rate", vec!["other_rate"]),
        ("alone", "taxes/rate", vec!["direct", "read"]),
        ("alone", "billing/taxes/rate", vec!["billing"]),
        ("reopened", "taxes/rate", vec!["direct", "read"]),
        ("reopened", "billing/taxes/rate", vec!["read"]),
        ("application", "taxes/rate", vec!["direct"]),
        ("application", "billing/taxes/rate", vec!["billing", "read"]),
    ] {
        let path = format!("app/models/{changed}.rb");
        let result = plan("rails", &fixtures.join(app), &path);
        assert_eq!(result["fallback_triggered"], false, "{result}");
        assert_eq!(result["warnings"], serde_json::json!([]), "{result}");
        let specs: Vec<_> = expected
            .iter()
            .map(|name| format!("spec/{name}_spec.rb"))
            .collect();
        assert_eq!(selected_files(&result), specs, "{app} {path}");
    }
}

#[test]
fn rails_mixin_order_links_each_possible_constant_directly() {
    let root = fixture("rails-mixins").join("order");
    for (model, specs) in [
        (
            "billing/rate",
            vec![
                "b",
                "child",
                "conditional",
                "eval",
                "evaluated",
                "local_prepend",
                "prepend",
                "wrapped",
            ],
        ),
        ("other/rate", vec!["b", "conditional", "plain", "prepend"]),
        ("parent/billing/rate", vec!["child"]),
        ("rate", vec!["evaluated", "extended", "top"]),
    ] {
        let changed = format!("app/models/{model}.rb");
        let result = plan("rails", &root, &changed);
        assert_eq!(result["fallback_triggered"], false, "{result}");
        let expected: Vec<_> = specs.iter().map(|s| format!("spec/{s}_spec.rb")).collect();
        assert_eq!(selected_files(&result), expected, "{changed}");
        for test in result["selected_tests"].as_array().unwrap() {
            assert_eq!(
                test["reasons"],
                serde_json::json!([{
                    "changed_file": changed,
                    "path": [changed, test["test_file"]],
                    "via": ["ruby"]
                }])
            );
        }
    }
}

#[test]
fn rails_resolves_mixin_names_and_warns_on_computed_arguments() {
    let root = fixture("rails-mixins").join("provider");
    let result = plan("rails", &root, "app/models/namespace/billing/rate.rb");
    assert_eq!(
        selected_files(&result),
        [
            "spec/direct_spec.rb",
            "spec/indirect_spec.rb",
            "spec/receipt_spec.rb"
        ]
    );
    assert_eq!(result["fallback_triggered"], false);
    let warnings = result["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{result}");
    assert_eq!(warnings[0]["type"], "ruby-mixin-unresolved");
    assert_eq!(warnings[0]["file"], "app/models/dynamic.rb");
    assert_eq!(warnings[0]["line"], 2);
}

#[test]
fn rails_mixin_names_follow_early_and_late_providers() {
    let root = fixture("rails-mixins").join("late-provider");
    let result = plan("rails", &root, "app/models/namespace/billing/rate.rb");
    assert_eq!(result["warnings"], serde_json::json!([]));
    assert_eq!(result["fallback_triggered"], false);
    assert_eq!(
        selected_files(&result),
        [
            "spec/child_spec.rb",
            "spec/control_spec.rb",
            "spec/receipt_spec.rb"
        ]
    );
}

#[test]
fn rails_rendering_keeps_implicit_consumers_within_the_app() {
    let root = fixture("rails-rendering");
    for changed in [
        "app/helpers/orders_helper.rb",
        "app/views/orders/index.html.erb",
        "app/views/orders/index.json.jbuilder",
    ] {
        let result = plan("rails", &root, changed);
        assert_eq!(
            selected_files(&result),
            [
                "test/controllers/orders_controller_test.rb",
                "test/helpers/orders_helper_test.rb"
            ],
            "{changed}: {result}"
        );
    }
}

#[test]
fn rails_literal_load_links_task_dependents_and_selects_their_specs() {
    let task = "lib/tasks/clean.rake";
    let expected = [
        "spec/lib/clean_spec.rb",
        "spec/lib/register_spec.rb",
        "spec/lib/setup_spec.rb",
    ];
    let result = query(&["tests", "plan", "rails", "--changed-file", task]);
    assert_eq!(result["fallback_triggered"], false, "{result}");
    assert_eq!(selected_files(&result), expected);

    let graph = query(&["dependents", task]);
    let files = graph["files"].as_array().unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, expected);
    for file in files {
        assert_eq!(file["via"], serde_json::json!(["ruby-require"]));
    }
}
