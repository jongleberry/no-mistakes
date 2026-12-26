use super::*;

#[test]
fn audit_camel_file_shape_errors_keep_the_normalized_cause() {
    let path = fixture("invalid-camel-observations.json");
    let mut options = request();
    options["observations"] = json!(path);
    let reason = tests_audit_json_impl(options.clone())
        .unwrap_err()
        .reason
        .clone();
    assert!(reason.contains(&path), "{reason}");
    assert!(reason.contains("expected a boolean"), "{reason}");
    assert!(!reason.contains("schemaVersion"), "{reason}");
    options["observations"] = json!(fixture("camel-observations.json"));
    assert!(tests_audit_json_impl(options).is_ok());
}

#[test]
fn audit_inline_errors_name_the_artifact_and_repair() {
    for field in ["plan", "observations"] {
        for artifact in [json!("invalid"), json!({})] {
            let mut options = request();
            options.as_object_mut().unwrap().remove(field);
            options[format!("{field}Json")] = artifact;
            let reason = tests_audit_json_impl(options).unwrap_err().reason;
            assert!(reason.contains(&format!("{field}Json")), "{reason}");
            assert!(
                reason.contains("regenerate a schema_version 1 artifact"),
                "{reason}"
            );
        }
    }
}

#[test]
fn audit_file_shape_errors_keep_the_path_and_location() {
    let path = fixture("observations.json");
    let options = json!({"plan":path, "observations":path});
    let reason = tests_audit_json_impl(options).unwrap_err().reason.clone();
    assert!(
        reason.contains(&format!("Invalid audit artifact {path}")),
        "{reason}"
    );
    assert!(reason.contains("unknown field `granularity`"), "{reason}");
    assert!(reason.contains("line 8 column 15"), "{reason}");
}

#[test]
fn audit_file_normalizes_nested_optional_fields_before_scope_validation() {
    let path = fixture("mixed-scope-plan.json");
    let content = std::fs::read_to_string(&path).unwrap();
    let observations = fixture("observations.json");
    for options in [
        json!({"plan":path, "observations":observations}),
        json!({"planJson":content, "observations":observations}),
    ] {
        let reason = tests_audit_json_impl(options).unwrap_err().reason.clone();
        assert!(
            reason.contains("must match the embedded TestPlan"),
            "{reason}"
        );
    }
    assert!(tests_audit_json_impl(request()).is_ok());
}
