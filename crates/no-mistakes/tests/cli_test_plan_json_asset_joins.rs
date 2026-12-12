// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{gitignore_fixture, plan, selected};
use serde_json::json;

const FIXTURE: &str = "../test-plan/json-asset-joins";

#[test]
fn json_asset_joins_follow_all_aliases_and_both_sides_of_a_rename() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    for (diff, expected) in [
        ("en.json.diff", json!(["blue.test.ts", "sky.test.ts"])),
        ("copies.diff", json!(["blue.test.ts", "sky.test.ts"])),
        ("aliases.json.diff", json!(["cloud.test.ts", "sky.test.ts"])),
        (
            "both.diff",
            json!(["blue.test.ts", "cloud.test.ts", "sky.test.ts"]),
        ),
    ] {
        let result = plan(fixture.path(), Some("vitest"), &["--diff", diff]);
        assert_eq!(selected(&result), expected, "{result:#}");
        assert_eq!(result["warnings"], json!([]));
        if diff == "en.json.diff" {
            insta::assert_snapshot!("joined_asset_reasons", result["selected_tests"].to_string());
        }
    }
}

#[test]
fn json_asset_joins_distinguish_empty_lookups_from_invalid_steps() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let run = |config: &str| {
        plan(
            fixture.path(),
            Some("vitest"),
            &["--diff", "en.json.diff", "--config", config],
        )
    };
    let empty = run("empty.yml");
    assert_eq!(selected(&empty), json!([]));
    assert_eq!(empty["warnings"], json!([]));
    let full = selected(&run("disabled.yml"));
    assert_eq!(full.as_array().unwrap().len(), 4);
    for (config, file) in [
        ("field.yml", "aliases"),
        ("missing.yml", "missing"),
        ("object.yml", "object"),
    ] {
        let result = run(config);
        assert_eq!(selected(&result), full);
        let warning = &result["warnings"][0];
        assert_eq!(warning["type"], "json-asset-key-fallback");
        assert!(warning["message"]
            .as_str()
            .unwrap()
            .contains(&format!("keyJoin step 2 (catalog/{file}.json)")));
    }
}

#[test]
fn json_asset_joins_read_git_endpoint_even_with_dirty_aliases() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    super::git(root, &["init", "-q"]);
    super::git(root, &["add", "."]);
    super::git(root, &["commit", "-qm", "before"]);
    super::git(root, &["apply", "en.json.diff"]);
    super::git(root, &["commit", "-qam", "after"]);
    super::git(root, &["apply", "aliases.json.diff"]);
    let result = plan(root, Some("vitest"), &["--base", "HEAD~1"]);
    assert_eq!(
        selected(&result),
        json!(["blue.test.ts", "sky.test.ts"]),
        "{result:#}"
    );
    assert_eq!(result["warnings"], json!([]));
}
