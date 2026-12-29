use super::*;
#[test]
fn selected_module_binding_serializes_the_public_report_and_rejects_missing_files() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/typescript-module-facts");
    let json = analyze_typescript_modules_json_impl(
        serde_json::json!({"root": root, "files": ["bindings.ts"]}),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["modules"][0]["complete"], true);
    assert_eq!(report["modules"][0]["imports"].as_array().unwrap().len(), 4);
    let gaps = analyze_typescript_modules_json_impl(serde_json::json!({"root": root, "files": ["dynamic.ts", "semantic-invalid.ts", "missing.ts", "invalid.ts", "unsupported.txt"]})).unwrap();
    let gaps: serde_json::Value = serde_json::from_str(&gaps).unwrap();
    assert!(gaps["modules"]
        .as_array()
        .unwrap()
        .iter()
        .all(|module| module["complete"] == false));
    let invalid = gaps["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|module| {
            module["fileName"]
                .as_str()
                .unwrap()
                .ends_with("/invalid.ts")
        })
        .unwrap();
    let diagnostic = &invalid["diagnostics"][0];
    assert_eq!(diagnostic["kind"], "parseError");
    let message = diagnostic["message"].as_str().unwrap();
    assert!(message.starts_with("1:"), "{message}");
    assert!(message.contains(": syntax error: "), "{message}");
    assert!(analyze_typescript_modules_json_impl(serde_json::json!({})).is_err());
    assert!(analyze_typescript_modules_json_impl(
        serde_json::json!({"root": root.join("bindings.ts"), "files": []})
    )
    .is_err());
    assert!(analyze_typescript_modules_json_impl(
        serde_json::json!({"files": [root.join("empty.ts")]})
    )
    .is_ok());
    assert!(analyze_typescript_modules_json_impl(serde_json::json!({"files": []})).is_ok());
}

#[test]
fn source_facts_match_disk_and_preserve_default_fields() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/typescript-module-facts");
    let name = "source-facts.ts";
    let text = std::fs::read_to_string(root.join(name)).unwrap();
    let query = |options| {
        let json = analyze_typescript_modules_json_impl(options).unwrap();
        serde_json::from_str::<serde_json::Value>(&json).unwrap()
    };
    let legacy = query(serde_json::json!({"root": root, "files": [name]}));
    let mut disk = query(serde_json::json!({"root": root, "files": [name], "sourceFacts": true}));
    let memory = query(serde_json::json!({
        "root": root, "files": [], "sourceFacts": true,
        "sources": [{"fileName": name, "text": text}]
    }));
    assert_eq!(disk, memory);
    let facts = disk["modules"][0]
        .as_object_mut()
        .unwrap()
        .remove("sourceFacts")
        .unwrap();
    assert_eq!(disk, legacy);
    let calls = &facts["calls"];
    assert!(calls[0]["initializerBindingId"].is_number());
    assert_eq!(
        calls[0]["initializerBindingId"],
        calls[1]["arguments"][0]["bindingId"]
    );
    assert_eq!(calls[0]["arguments"][0]["property"], "field");
    assert_eq!(
        facts["writes"][0]["bindingId"],
        calls[5]["callee"]["bindingId"]
    );
    assert!(calls
        .as_array()
        .unwrap()
        .iter()
        .all(|call| call["mayBeSkipped"] == false));
    let optional = query(serde_json::json!({
        "root": root, "files": ["source-optional-calls.ts"], "sourceFacts": true
    }));
    assert_eq!(optional["modules"][0]["complete"], true);
    let rows = optional["modules"][0]["sourceFacts"]["calls"]
        .as_array()
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|call| [
                call["optional"].as_bool().unwrap(),
                call["mayBeSkipped"].as_bool().unwrap()
            ])
            .collect::<Vec<_>>(),
        vec![
            [true, true],
            [false, true],
            [false, true],
            [true, true],
            [false, true],
            [false, false],
            [false, false],
            [false, true],
            [false, true],
        ]
    );
    let objects = &facts["objects"];
    assert_eq!(objects[0]["properties"][1]["effective"], true);
    assert_eq!(objects[1]["properties"][0]["effective"], false);
    assert_eq!(objects[8]["properties"][0]["value"]["kind"], "unknown");
}
