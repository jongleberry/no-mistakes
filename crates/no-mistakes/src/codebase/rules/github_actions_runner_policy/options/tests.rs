use super::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use std::collections::{BTreeMap, BTreeSet};

fn job(workflow: &str, name: &str) -> WorkflowJob {
    WorkflowJob {
        workflow: workflow.into(),
        job: name.into(),
    }
}

#[test]
fn option_compilation_trims_values_and_rejects_normalized_conflicts() {
    let opts = compile(Options {
        allowed_labels: Some(vec![" fleet ".into()]),
        required_jobs: BTreeMap::from([(" ./ci.yml:build ".into(), " fleet ".into())]),
        exact_label_jobs: BTreeMap::from([(" GpU ".into(), vec![" ./ci.yml:build ".into()])]),
        restricted_labels: BTreeMap::from([(
            " FlEeT ".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                disallowed_action_prefixes: vec![" docker:// ".into()],
            },
        )]),
        exclude_paths: vec![".github/workflows/skip*.yml".into()],
    })
    .unwrap();
    assert_eq!(
        opts.allowed_labels.unwrap(),
        BTreeSet::from(["fleet".into()])
    );
    assert_eq!(opts.required_jobs.values().next().unwrap(), "fleet");
    assert_eq!(
        opts.exact_label_jobs["GpU"],
        BTreeSet::from([job("ci.yml", "build")])
    );
    assert_eq!(opts.exact_label_index["gpu"], "GpU");
    assert_eq!(
        opts.restricted_labels["FlEeT"].disallowed_action_prefixes,
        ["docker://"]
    );
    assert_eq!(opts.restricted_label_index["fleet"], "FlEeT");
    assert!(opts.exclude_paths.is_match(".github/workflows/skip-ci.yml"));

    for raw in [
        serde_json::json!({"requiredJobs": {"ci.yml:build": "a", "./ci.yml:build": "b"}}),
        serde_json::json!({"exactLabelJobs": {"gpu": [], " GPU ": []}}),
        serde_json::json!({"restrictedLabels": {"gpu": {}, " GPU ": {}}}),
        serde_json::json!({"restrictedLabels": {"gpu": {"disallowedActionPrefixes": [""]}}}),
    ] {
        let opts: Options = serde_json::from_value(raw).unwrap();
        assert!(compile(opts).is_err());
    }
}

#[test]
fn exclusion_globs_compile_and_match_only_selected_workflow_paths() {
    let opts = compile(Options {
        exclude_paths: vec![
            ".github/workflows/legacy/*.yml".into(),
            ".github/workflows/generated-*.yml".into(),
        ],
        ..Options::default()
    })
    .unwrap();

    for path in [
        ".github/workflows/legacy/ci.yml",
        ".github/workflows/generated-nightly.yml",
    ] {
        assert!(opts.exclude_paths.is_match(path), "{path}");
    }
    for path in [
        ".github/workflows/ci.yml",
        ".github/workflows/legacy/ci.yaml",
    ] {
        assert!(!opts.exclude_paths.is_match(path), "{path}");
    }
}

#[test]
fn option_compilation_rejects_invalid_selector_and_glob_shapes() {
    for raw in [
        serde_json::json!({"allowedLabels": []}),
        serde_json::json!({"allowedLabels": ["\t"]}),
        serde_json::json!({"requiredJobs": {" ": "fleet"}}),
        serde_json::json!({"requiredJobs": {"ci.yml:": "fleet"}}),
        serde_json::json!({"requiredJobs": {"ci.yml:build": " "}}),
        serde_json::json!({"exactLabelJobs": {" ": ["ci.yml:build"]}}),
        serde_json::json!({"exactLabelJobs": {"fleet": ["build"]}}),
        serde_json::json!({"exactLabelJobs": {"fleet": ["nested/ci.yml:build"]}}),
        serde_json::json!({"restrictedLabels": {" ": {}}}),
        serde_json::json!({"restrictedLabels": {"fleet": {"disallowedActionPrefixes": [" "]}}}),
        serde_json::json!({"excludePaths": ["["]}),
    ] {
        let options: Options = serde_json::from_value(raw).unwrap();
        assert!(compile(options).is_err());
    }
}
