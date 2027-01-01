use super::validate;
use crate::v2::schema::{GeneratedSourceConfig, NoMistakesConfig};

fn config_with(entries: Vec<GeneratedSourceConfig>) -> NoMistakesConfig {
    NoMistakesConfig {
        generated_sources: entries,
        ..NoMistakesConfig::default()
    }
}

fn entry(name: Option<&str>, inputs: &[&str], outputs: &[&str]) -> GeneratedSourceConfig {
    GeneratedSourceConfig {
        name: name.map(ToString::to_string),
        inputs: inputs.iter().map(ToString::to_string).collect(),
        outputs: outputs.iter().map(ToString::to_string).collect(),
    }
}

#[test]
fn valid_declarations_pass() {
    let config = config_with(vec![
        entry(
            Some("openapi"),
            &["api.yaml", "redocly.yaml"],
            &["client.d.ts"],
        ),
        entry(None, &["proto/**/*.proto"], &["gen/**/*_pb.ts"]),
        entry(Some("custom"), &["./schema.json"], &["./types.ts"]),
    ]);
    assert!(validate(&config).is_ok());
}

#[test]
fn rejects_blank_name_with_fix() {
    let err = validate(&config_with(vec![entry(
        Some("   "),
        &["a.yaml"],
        &["b.ts"],
    )]))
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("generatedSources[0].name must not be blank"),
        "{err}"
    );
    assert!(
        err.contains("remove `name` or set a non-empty label"),
        "{err}"
    );
}

#[test]
fn rejects_duplicate_names_with_fix() {
    let err = validate(&config_with(vec![
        entry(Some("openapi"), &["a.yaml"], &["a.d.ts"]),
        entry(Some(" openapi "), &["b.yaml"], &["b.d.ts"]),
    ]))
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("generatedSources[1].name duplicates `openapi`"),
        "{err}"
    );
    assert!(err.contains("use a distinct name or omit `name`"), "{err}");
}

#[test]
fn rejects_empty_inputs_and_outputs_with_fix() {
    let err = validate(&config_with(vec![entry(Some("broken"), &[], &["out.ts"])]))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("generatedSources[0].inputs must list at least one"),
        "{err}"
    );
    assert!(
        err.contains("add the schema, spec, or generator config paths"),
        "{err}"
    );

    let err = validate(&config_with(vec![entry(Some("broken"), &["in.yaml"], &[])]))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("generatedSources[0].outputs must list at least one"),
        "{err}"
    );
    assert!(err.contains("add the paths the generator writes"), "{err}");
}

#[test]
fn rejects_invalid_patterns_with_fix() {
    let cases = [
        (
            "   ",
            "must not be blank",
            "provide a repository-relative file path or glob",
        ),
        (
            "!api.yaml",
            "leading `!` negation is not supported",
            "list positive repository-relative paths or globs",
        ),
        (
            "/abs/api.yaml",
            "must be repository-relative",
            "remove the leading slash or drive prefix",
        ),
        (
            r"C:\abs\api.yaml",
            "must be repository-relative",
            "remove the leading slash or drive prefix",
        ),
        (
            "../outside/api.yaml",
            "must stay inside the repository root",
            "replace `..` with a repository-relative path or glob",
        ),
        (
            "api/[broken.yaml",
            "contains invalid glob",
            "fix the glob syntax",
        ),
    ];
    for (pattern, expected_reason, expected_fix) in cases {
        let err = validate(&config_with(vec![entry(
            Some("bad"),
            &[pattern],
            &["out.ts"],
        )]))
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("generatedSources[0].inputs[0]"),
            "{pattern}: {err}"
        );
        assert!(err.contains(expected_reason), "{pattern}: {err}");
        assert!(err.contains(expected_fix), "{pattern}: {err}");
    }
}
