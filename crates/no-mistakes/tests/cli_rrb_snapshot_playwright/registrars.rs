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
        assert_eq!(
            report(source, config, PLAIN),
            report(source, config, SHARED),
            "{config}"
        );
    }
}
