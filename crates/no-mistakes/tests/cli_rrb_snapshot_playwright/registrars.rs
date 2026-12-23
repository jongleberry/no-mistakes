//! Every saved helper case must report the same under both registrars. A test
//! from `@playwright/test` is only checked where the single-file lint rules
//! cannot see it, which a followed helper has to turn on.

use super::super::saved_fixture;

const PLAIN: &str = "import { test } from '@playwright/test';";
const SHARED: &str = "import { test } from '../support';";
const EXPECT: &str = "import { expect } from '@playwright/test';";

fn report(source: &str, config: &str, registrar: &str) -> serde_json::Value {
    let fixture = saved_fixture::materialize("../test-cases/check-runner", source);
    for entry in std::fs::read_dir(fixture.path().join("e2e")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        // Line numbers stay the same: the imports are rewritten in place.
        let text = text
            .replace(
                "import { test, expect } from '@playwright/test';",
                &format!("{registrar} {EXPECT}"),
            )
            .replace(PLAIN, registrar)
            .replace(SHARED, registrar);
        std::fs::write(path, text).unwrap();
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(fixture.path())
        .args(["--config", config])
        .output()
        .unwrap();
    let mut report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    // Incomplete entries name files under the temporary root.
    for entry in report["incomplete"].as_array_mut().into_iter().flatten() {
        let file = std::path::Path::new(entry["file"].as_str().unwrap());
        entry["file"] = file.file_name().unwrap().to_str().into();
    }
    serde_json::json!([report["rules"], report["incomplete"]])
}

#[test]
fn playwright_test_flow_helpers_match_under_both_registrars() {
    let source = "playwright-test-flow/helpers";
    for config in [".no-mistakes.yml", ".no-mistakes-default.yml"] {
        let plain = report(source, config, PLAIN);
        assert_eq!(plain, report(source, config, SHARED), "{config}");
        assert_every_route_is_reported(&plain, config);
    }
}

/// Each test in `handles.spec.ts` reaches a page one way and navigates it, so
/// none may pass silently.
fn assert_every_route_is_reported(report: &serde_json::Value, config: &str) {
    let spec = include_str!(
        "../../../../test-cases/check-runner/playwright-test-flow/helpers/e2e/handles.spec.ts"
    );
    let reported: Vec<u64> = report
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entries| entries.as_array().into_iter().flatten())
        .filter(|entry| {
            let file = entry["file"].as_str().unwrap();
            file.ends_with("handles.spec.ts")
        })
        .map(|entry| match entry["line"].as_u64() {
            Some(line) => line,
            None => {
                let message = entry["message"].as_str().unwrap();
                let line = message.strip_prefix("test on line ").unwrap();
                line.split(':').next().unwrap().parse().unwrap()
            }
        })
        .collect();
    for (index, line) in spec.lines().enumerate() {
        if line.starts_with("test('") {
            let start = index as u64 + 1;
            assert!(
                reported.iter().any(|at| (start..start + 3).contains(at)),
                "{config}: {line}"
            );
        }
    }
}
