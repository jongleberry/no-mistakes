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
    let overlap = run("overlap.yml");
    assert_eq!(selected(&overlap), full);
    super::assert_fallback(
        &overlap,
        "catalog/translations/en.json",
        "multiple JSON asset policies apply",
    );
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

#[test]
fn json_asset_joins_preserve_duplicate_alias_order_and_check_unmapped_readers() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    std::fs::copy(
        root.join("duplicate-alias.txt"),
        root.join("catalog/aliases.json"),
    )
    .unwrap();
    let reordered = plan(root, Some("vitest"), &["--diff", "reorder.diff"]);
    assert_eq!(
        selected(&reordered),
        json!(["sky.test.ts"]),
        "{reordered:#}"
    );

    std::fs::copy(root.join("direct-reader.txt"), root.join("direct.test.ts")).unwrap();
    let run = |config: &str| {
        plan(
            root,
            Some("vitest"),
            &["--config", config, "--diff", "en.json.diff"],
        )
    };
    let empty = run("empty.yml");
    assert_eq!(selected(&empty), selected(&run("disabled.yml")));
    super::assert_fallback(
        &empty,
        "catalog/translations/en.json",
        "untraceable catalog access in direct.test.ts",
    );
}

#[test]
fn json_asset_joins_match_nested_object_and_wrapped_record_spellings() {
    for (shape, reader) in [
        ("nested", "nested"),
        ("wrapped-object", "wrapped-object"),
        ("wrapped", "wrapped"),
        ("empty-object", "nested"),
        ("nested-array", "nested-array"),
        ("id-array", "id-array"),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        let root = fixture.path();
        std::fs::copy(
            root.join(format!("{shape}.txt")),
            root.join("catalog/translations/en.json"),
        )
        .unwrap();
        std::fs::copy(
            root.join(format!("{reader}-reader.txt")),
            root.join("reader.ts"),
        )
        .unwrap();
        let result = plan(root, Some("vitest"), &["--diff", &format!("{shape}.diff")]);
        assert_eq!(
            selected(&result),
            json!(["blue.test.ts", "sky.test.ts"]),
            "{shape}: {result:#}"
        );
        assert_eq!(result["warnings"], json!([]));
    }
}

#[test]
fn json_asset_joins_preserve_dotted_object_ids_and_warn_on_wrapper_collisions() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    let copy = |from: &str, to: &str| std::fs::copy(root.join(from), root.join(to)).unwrap();
    copy("wrapped-object-reader.txt", "reader.ts");
    copy("wrapped-object.txt", "catalog/translations/en.json");
    copy("colliding-copies.txt", "catalog/copies.json");
    let ambiguous = plan(root, Some("vitest"), &["--diff", "wrapped-object.diff"]);
    let disabled = plan(
        root,
        Some("vitest"),
        &["--diff", "wrapped-object.diff", "--config", "disabled.yml"],
    );
    assert_eq!(selected(&ambiguous), selected(&disabled));
    super::assert_fallback(
        &ambiguous,
        "catalog/translations/en.json",
        "ambiguous JSON object ID",
    );
    insta::assert_snapshot!("ambiguous_object_join", ambiguous["warnings"].to_string());

    copy("dotted-object.txt", "catalog/translations/en.json");
    copy("dotted-copies.txt", "catalog/copies.json");
    copy("dotted-aliases.txt", "catalog/aliases.json");
    let dotted = plan(root, Some("vitest"), &["--diff", "dotted-object.diff"]);
    assert_eq!(selected(&dotted), json!(["blue.test.ts", "sky.test.ts"]));
    assert_eq!(dotted["warnings"], json!([]));
}

#[test]
fn json_asset_joins_do_not_treat_a_nested_field_as_a_sibling_record_id() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    for (from, to) in [
        ("deep-object.txt", "catalog/translations/en.json"),
        ("deep-object-reader.txt", "reader.ts"),
        ("deep-copies.txt", "catalog/copies.json"),
        ("deep-aliases.txt", "catalog/aliases.json"),
    ] {
        std::fs::copy(root.join(from), root.join(to)).unwrap();
    }
    let result = plan(root, Some("vitest"), &["--diff", "deep-object.diff"]);
    let disabled = plan(
        root,
        Some("vitest"),
        &["--diff", "deep-object.diff", "--config", "disabled.yml"],
    );
    assert_eq!(selected(&result), selected(&disabled));
    super::assert_fallback(
        &result,
        "catalog/translations/en.json",
        "ambiguous JSON object ID",
    );
    insta::assert_snapshot!("deep_object_join", result["warnings"].to_string());
}

#[test]
fn json_asset_joins_retain_array_paths_even_when_record_ids_match() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let result = plan(
        fixture.path(),
        Some("vitest"),
        &["--diff", "collision.diff"],
    );
    assert_eq!(
        selected(&result),
        json!(["blue.test.ts", "rain.test.ts", "sky.test.ts"])
    );
    assert_eq!(result["warnings"], json!([]));
    insta::assert_snapshot!(
        "wrapped_record_reasons",
        result["selected_tests"].to_string()
    );
}

#[test]
fn json_asset_joins_keep_an_edited_record_named_after_its_wrapper() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let result = plan(
        fixture.path(),
        Some("vitest"),
        &["--diff", "wrapper-id.diff"],
    );
    assert_eq!(selected(&result), json!(["rain.test.ts"]));
    assert_eq!(result["warnings"], json!([]));
}

#[test]
fn json_asset_joins_follow_both_a_record_and_the_array_that_contains_it() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    for (from, to) in [
        ("id-array.txt", "catalog/translations/en.json"),
        ("id-array-reader.txt", "reader.ts"),
        ("id-array-copies.txt", "catalog/copies.json"),
        ("id-array-aliases.txt", "catalog/aliases.json"),
    ] {
        std::fs::copy(root.join(from), root.join(to)).unwrap();
    }
    let result = plan(root, Some("vitest"), &["--diff", "id-array.diff"]);
    assert_eq!(
        selected(&result),
        json!(["blue.test.ts", "rain.test.ts", "sky.test.ts"])
    );
    assert_eq!(result["warnings"], json!([]));
    insta::assert_snapshot!(
        "array_and_record_reasons",
        result["selected_tests"].to_string()
    );
}

#[test]
fn json_asset_joins_keep_wrapped_object_ids_above_record_arrays() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    for (from, to) in [
        ("wrapped-choices.txt", "catalog/translations/en.json"),
        ("wrapped-choices-reader.txt", "reader.ts"),
    ] {
        std::fs::copy(root.join(from), root.join(to)).unwrap();
    }
    let result = plan(root, Some("vitest"), &["--diff", "wrapped-choices.diff"]);
    assert_eq!(selected(&result), json!(["blue.test.ts", "sky.test.ts"]));
    assert_eq!(result["warnings"], json!([]));
    insta::assert_snapshot!("wrapped_choices", result["selected_tests"].to_string());
    let unmapped = plan(
        root,
        Some("vitest"),
        &["--diff", "wrapped-choices.diff", "--config", "empty.yml"],
    );
    assert_eq!(selected(&unmapped), json!([]));
    assert_eq!(unmapped["warnings"], json!([]));
}

#[test]
fn json_asset_joins_exclude_the_container_for_record_only_readers() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let root = fixture.path();
    std::fs::copy(root.join("record-reader.txt"), root.join("reader.ts")).unwrap();
    let result = plan(root, Some("vitest"), &["--diff", "collision.diff"]);
    assert_eq!(selected(&result), json!(["sky.test.ts"]));
    assert_eq!(result["warnings"], json!([]));
    insta::assert_snapshot!("record_only", result["selected_tests"].to_string());
    let wrapper = plan(root, Some("vitest"), &["--diff", "wrapper-id.diff"]);
    assert_eq!(selected(&wrapper), json!(["rain.test.ts"]));
}

#[test]
fn json_asset_joins_keep_container_aliases_for_uncertain_readers() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let root = fixture.path();
    for reader in [
        "mixed-reader.txt",
        "remapped-reader.txt",
        "fallback-reader.txt",
    ] {
        std::fs::copy(root.join(reader), root.join("reader.ts")).unwrap();
        let result = plan(root, Some("vitest"), &["--diff", "collision.diff"]);
        assert_eq!(
            selected(&result),
            json!(["blue.test.ts", "rain.test.ts", "sky.test.ts"]),
            "{reader}: {result:#}"
        );
        assert_eq!(result["warnings"], json!([]));
    }
}

#[test]
fn json_asset_joins_keep_aliases_shared_by_wrapper_and_record() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let root = fixture.path();
    std::fs::copy(root.join("record-reader.txt"), root.join("reader.ts")).unwrap();
    std::fs::copy(
        root.join("shared-aliases.txt"),
        root.join("catalog/aliases.json"),
    )
    .unwrap();
    let result = plan(root, Some("vitest"), &["--diff", "collision.diff"]);
    assert_eq!(selected(&result), json!(["sky.test.ts"]));
    assert_eq!(result["warnings"], json!([]));
}

#[test]
fn json_asset_joins_keep_every_reader_when_the_array_disappears() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-collision");
    let root = fixture.path();
    std::fs::copy(root.join("record-reader.txt"), root.join("reader.ts")).unwrap();
    let result = plan(root, Some("vitest"), &["--diff", "removed.diff"]);
    assert_eq!(
        selected(&result),
        json!(["blue.test.ts", "rain.test.ts", "sky.test.ts"])
    );
    super::assert_fallback(
        &result,
        "catalog/translations/en.json",
        "was added or removed",
    );
    insta::assert_snapshot!("removed_array", result["warnings"].to_string());
}
