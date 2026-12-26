use super::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use wait_timeout::ChildExt;

type Binding = fn(Value) -> napi::Result<String>;

fn verify(binding: Binding, kind: &str, fixture: &str, options: Value) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    let mut direct = options.clone();
    direct["root"] = json!(root);
    let mut report = options;
    report["type"] = json!(kind);
    let batch = json!({"root": root, "reports": [report]});
    let calls: [(Binding, Value); 2] = [
        (binding, direct),
        (crate::analyze_project::analyze_project_value_impl, batch),
    ];
    for (api, args) in calls {
        let input = napi::bindgen_prelude::Buffer::from(args.to_string().into_bytes());
        let Err(error) = crate::async_task::observed::execute_json(&input, api, false) else {
            panic!("{kind} accepted a missing file");
        };
        assert!(
            error.reason.contains("not a file: Missing.tsx"),
            "{kind}: {}",
            error.reason
        );
    }
}

#[test]
fn frontend_missing_paths_reach_direct_and_batched_bindings() {
    let react = "../../test-cases/react-traits-components/nested/fixture";
    let playwright = "../../fixtures/parser-count/playwright";
    let files = json!({"files": ["Missing.tsx"]});
    verify(
        crate::playwright_related_json_impl,
        "playwrightRelated",
        playwright,
        files.clone(),
    );
    verify(
        crate::playwright_tests_json_impl,
        "playwrightTests",
        playwright,
        files.clone(),
    );
    verify(
        crate::react_analyze_json_impl,
        "reactAnalyze",
        react,
        files.clone(),
    );
    verify(crate::react_check_json_impl, "reactCheck", react, files);
    verify(
        crate::react_usages_json_impl,
        "reactUsages",
        react,
        json!({"target": "app/components/Parent.tsx", "targets": ["Missing.tsx"]}),
    );
    verify(
        crate::data_pw_json_impl,
        "dataPw",
        "../../test-cases/codebase-analysis/data-pw/fixture",
        json!({"value": "search-bar", "scan": ["Missing.tsx"]}),
    );
}

fn playwright_prewarm_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright"),
    )
}

fn playwright_prewarm_request() -> Value {
    let root = playwright_prewarm_fixture();
    json!({
        "root": root.display().to_string(),
        "reports": [
            { "type": "playwrightCheck" },
            { "type": "playwrightEdges" },
            { "type": "playwrightRelated", "files": ["app/page.tsx"] },
            { "type": "playwrightTests", "files": ["app/page.tsx"] }
        ]
    })
}

fn assert_playwright_prewarm_dispatch() {
    let request = playwright_prewarm_request();
    let root_json = request["root"].as_str().unwrap();
    let standalone = [
        crate::playwright_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root_json }).to_string(),
        ))
        .unwrap(),
        crate::playwright_edges_json_impl(crate::options::test_json_arg(
            json!({ "root": root_json }).to_string(),
        ))
        .unwrap(),
        crate::playwright_related_json_impl(crate::options::test_json_arg(
            json!({ "root": root_json, "files": ["app/page.tsx"] }).to_string(),
        ))
        .unwrap(),
        crate::playwright_tests_json_impl(crate::options::test_json_arg(
            json!({ "root": root_json, "files": ["app/page.tsx"] }).to_string(),
        ))
        .unwrap(),
    ]
    .map(|value| serde_json::from_str::<Value>(&value).unwrap());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let options = parse_options_value::<AnalyzeProjectOptions>(request).unwrap();
    let context = pool
        .install(|| context::AnalyzeProjectContext::prepare(&options))
        .unwrap();
    assert_eq!(context.initialized_playwright_analysis_count(), 1);
    let output = pool
        .install(|| analyze_project_with_context(&options, &context))
        .unwrap();
    let value = serde_json::to_value(output).unwrap();

    for (index, expected) in standalone.iter().enumerate() {
        assert_eq!(&value["reports"][index]["result"], expected);
    }
}

#[test]
fn analyze_project_prewarms_shared_playwright_analysis_before_parallel_reports() {
    if std::env::var_os("NO_MISTAKES_PLAYWRIGHT_PREWARM_SUBPROCESS").is_some() {
        assert_playwright_prewarm_dispatch();
        return;
    }

    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args([
            "--exact",
            "analyze_project::playwright_prewarm_tests::analyze_project_prewarms_shared_playwright_analysis_before_parallel_reports",
        ])
        .env("NO_MISTAKES_PLAYWRIGHT_PREWARM_SUBPROCESS", "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = child.spawn().unwrap();
    let Some(status) = child.wait_timeout(Duration::from_secs(60)).unwrap() else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("Playwright prewarm dispatch subprocess did not complete within 60 seconds");
    };
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        status.success(),
        "Playwright prewarm subprocess failed: {status}\n{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("1 passed"),
        "Playwright prewarm child did not run the test: {stdout}"
    );
}
