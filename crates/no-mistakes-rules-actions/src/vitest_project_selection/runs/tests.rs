use super::super::options::{compile, Compiled};
use super::super::{Options, ProjectOption};
use super::{check_parsed, yaml_line};
use crate::download_integrity::gha_kind;
use crate::run_scripts::scalar_name;
use crate::script_expressions::StepRun;
use no_mistakes_rule_kernel::finding::RuleFinding;

fn check_source(rel: &str, source: &str, compiled: &Compiled) -> Vec<RuleFinding> {
    let Some(action) = gha_kind(rel) else {
        return Vec::new();
    };
    let source = source.trim_start_matches('\u{feff}');
    let Ok(value) = serde_yaml::from_str(source) else {
        return Vec::new();
    };
    check_parsed(rel, source, &value, action, compiled)
}

#[test]
fn workflow_scan_reports_configured_files_only() {
    let compiled = compile(&Options {
        projects: vec![ProjectOption {
            project: "widgets".to_string(),
            workflows: vec![
                ".github/workflows/widgets.yml".to_string(),
                ".github/workflows/broken.yml".to_string(),
                ".github/actions/widgets/action.yml".to_string(),
                ".github/actions/orders/action.yml".to_string(),
            ],
            name_filters: Some("allow".to_string()),
        }],
    })
    .unwrap();
    assert!(check_source("README.md", "jobs: {}", &compiled).is_empty());
    assert!(check_source(
        ".github/workflows/orders.yml",
        "name: Orders\non: push\njobs:\n  unit:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pnpm exec vitest run --project widgets src/orders.test.ts\n",
        &compiled,
    )
    .is_empty());
    assert!(check_source(".github/workflows/broken.yml", "jobs: [", &compiled).is_empty());
    assert!(check_source(
        ".github/actions/orders/action.yml",
        "name: Orders\ndescription: orders\nruns:\n  using: node20\n  main: index.js\n",
        &compiled,
    )
    .is_empty());
    assert!(check_source(
        ".github/actions/widgets/action.yml",
        "runs:\n  using: composite\n",
        &compiled,
    )
    .is_empty());
    let composite = "name: Widgets\ndescription: widgets\nruns:\n  using: composite\n  steps:\n    - run: pnpm exec vitest run --project widgets src/widgets.test.ts\n";
    let hits = check_source(".github/actions/widgets/action.yml", composite, &compiled);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].message.contains("composite step 1"), "{hits:?}");
    assert_eq!(hits[0].target.as_deref(), Some("src/widgets.test.ts"));
    let workflow = "name: Widgets\non: push\njobs:\n  skipped: 1\n  unit:\n    steps: 1\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: 1\n      - run: pnpm exec vitest run --project widgets src/widgets.test.ts\n";
    let hits = check_source(".github/workflows/widgets.yml", workflow, &compiled);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].message.contains("job `build` step 2"), "{hits:?}");
    let quoted = "name: Widgets\non: push\njobs:\n  unit:\n    runs-on: ubuntu-latest\n    steps:\n      - run: \"pnpm exec vitest run --project widgets src/widgets.test.ts\\necho done\"\n";
    let hits = check_source(".github/workflows/widgets.yml", quoted, &compiled);
    assert_eq!(hits.len(), 1, "{hits:?}");
    let flow = "name: Widgets\non: push\njobs:\n  unit:\n    runs-on: ubuntu-latest\n    steps: [{run: pnpm exec vitest run --project widgets src/widgets.test.ts}]\n";
    let hits = check_source(".github/workflows/widgets.yml", flow, &compiled);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].line, 6, "{hits:?}");
}

#[test]
fn yaml_lines_follow_the_located_script() {
    let located = StepRun {
        job: "unit".to_string(),
        step: 1,
        item_line: 4,
        lines: vec![(8, "pnpm exec vitest".to_string())],
    };
    assert_eq!(yaml_line(None, "pnpm", 1, "pnpm"), 1);
    assert_eq!(
        yaml_line(
            Some(&StepRun {
                job: "unit".to_string(),
                step: 1,
                item_line: 4,
                lines: Vec::new(),
            }),
            "pnpm",
            1,
            "pnpm"
        ),
        1
    );
    assert_eq!(yaml_line(Some(&located), "pnpm", 1, "pnpm"), 8);
    assert_eq!(yaml_line(Some(&located), "pnpm", 3, "pnpm"), 8);
    let split = StepRun {
        job: "unit".to_string(),
        step: 1,
        item_line: 4,
        lines: vec![
            (8, "echo done".to_string()),
            (9, "src/widgets.test.ts".to_string()),
        ],
    };
    assert_eq!(
        yaml_line(
            Some(&split),
            "src/widgets.test.ts",
            1,
            "src/widgets.test.ts"
        ),
        9
    );
    assert_eq!(
        yaml_line(Some(&split), "src/widgets.test.ts", 1, "missing"),
        8
    );
    assert_eq!(
        scalar_name(&serde_yaml::Value::String("unit".to_string())),
        "unit"
    );
    assert_eq!(
        scalar_name(&serde_yaml::Value::String(String::new())),
        "job"
    );
    assert_eq!(scalar_name(&serde_yaml::Value::from(1_i64)), "1");
    assert_eq!(scalar_name(&serde_yaml::Value::Bool(true)), "true");
    assert_eq!(scalar_name(&serde_yaml::Value::Null), "job");
}
