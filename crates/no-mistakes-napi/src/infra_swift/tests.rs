use super::*;
use crate::options::parse_options;
use serde_json::json;
use std::path::PathBuf;

fn fixture_root(name: &str) -> String {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
    .display()
    .to_string()
}

#[test]
fn infra_resource_refs_impl_returns_referencing_blocks() {
    let options = json!({
        "root": fixture_root("terraform-basic"),
        "address": "aws_route53_record.foo",
    })
    .to_string();
    let output = infra_resource_refs_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(output.contains("aws_lb.web"));
}

#[test]
fn infra_outputs_impl_returns_exports() {
    let options = json!({
        "root": fixture_root("terraform-basic"),
        "moduleDir": "infra/modules/network",
    })
    .to_string();
    let output = infra_outputs_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(output.contains("zone_id"));
}

#[test]
fn infra_test_for_impl_returns_covering_tests() {
    let options = json!({
        "root": fixture_root("terraform-basic"),
        "tfFile": "infra/envs/prod/main.tf",
    })
    .to_string();
    let output = infra_test_for_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(output.contains("network.test.mts"));
}

#[test]
fn infra_impls_require_their_arguments() {
    let options = json!({ "root": fixture_root("terraform-basic") }).to_string();
    assert!(infra_resource_refs_json_impl(crate::options::test_json_arg(options.clone())).is_err());
    assert!(infra_outputs_json_impl(crate::options::test_json_arg(options.clone())).is_err());
    assert!(infra_test_for_json_impl(crate::options::test_json_arg(options)).is_err());
}

#[test]
fn infra_queries_reject_mistyped_paths_and_undeclared_addresses() {
    let root = fixture_root("terraform-basic");
    let missing_tf = json!({"root": root, "tfFile": "infra/envs/prod/missing.tf"});
    assert!(infra_test_for_json_impl(crate::options::test_json_arg(missing_tf)).is_err());
    let missing_dir = json!({"root": root, "moduleDir": "infra/modules/missing"});
    assert!(infra_outputs_json_impl(crate::options::test_json_arg(missing_dir)).is_err());
    let missing_address = json!({"root": root, "address": "aws_route53_record.typo"});
    assert!(infra_resource_refs_json_impl(crate::options::test_json_arg(missing_address)).is_err());
    let declared_unreferenced = json!({"root": root, "address": "aws_lb.web"});
    assert_eq!(
        infra_resource_refs_json_impl(crate::options::test_json_arg(declared_unreferenced))
            .unwrap(),
        "[]"
    );
}

#[test]
fn swift_importers_impl_returns_importers() {
    let options = json!({
        "root": fixture_root("swift-test-plan"),
        "file": "swift-clients/core/Sources/ExampleAPI/Endpoint.swift",
    })
    .to_string();
    let output = swift_importers_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(output.contains("APIClient.swift"));
}

#[test]
fn swift_test_targets_impl_returns_targets() {
    let options = json!({
        "root": fixture_root("swift-test-plan"),
        "file": "swift-clients/core/Sources/ExampleAPI/Endpoint.swift",
    })
    .to_string();
    let output = swift_test_targets_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(output.contains("ExampleCoreTests"));
}

#[test]
fn swift_test_targets_impl_uses_base_commands() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-native-topology/fixture"),
    );
    let config = root.join("runner-argv.no-mistakes.yml");
    let options = json!({
        "root": root.display().to_string(),
        "config": config.display().to_string(),
        "file": "swift-clients/core/Sources/ExampleCore/APIClient.swift",
    })
    .to_string();
    let output = swift_test_targets_json_impl(crate::options::test_json_arg(options)).unwrap();
    assert!(
        output.contains(r#"host'\\''s swift"#),
        "android command should use the declared runner: {output}"
    );
    assert!(
        output.contains("swift test --package-path 'swift-clients/core'"),
        "core stays the default toolchain: {output}"
    );
}

#[test]
fn swift_impls_require_file() {
    let options = json!({ "root": fixture_root("swift-test-plan") }).to_string();
    assert!(swift_importers_json_impl(crate::options::test_json_arg(options.clone())).is_err());
    assert!(swift_test_targets_json_impl(crate::options::test_json_arg(options)).is_err());
}

#[test]
fn swift_queries_reject_mistyped_paths_but_accept_valid_unmatched_paths() {
    let root = fixture_root("swift-test-plan");
    for function in [swift_importers_json_impl, swift_test_targets_json_impl] {
        let missing = json!({"root": root, "file": "swift-clients/core/Sources/None.swift"});
        let error = function(crate::options::test_json_arg(missing)).unwrap_err();
        assert!(error.reason.contains("not a file"), "{error}");
        let clean =
            json!({"root": root, "file": "swift-clients/core/Sources/ExampleAPI/Endpoint.swift"});
        assert!(function(crate::options::test_json_arg(clean)).is_ok());
    }
}

#[test]
fn swift_xcode_importers_and_test_targets_impl_work() {
    let options = json!({
        "root": fixture_root("swift-xcode-project"),
        "file": "Packages/AcmeKit/Sources/AcmeKit/Formatter.swift",
    })
    .to_string();
    let importers: serde_json::Value = serde_json::from_str(
        &swift_importers_json_impl(crate::options::test_json_arg(options.clone())).unwrap(),
    )
    .unwrap();
    assert!(
        importers["importers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["file"].as_str().unwrap().contains("Router.swift")),
        "{importers}"
    );
    assert_eq!(importers["warnings"].as_array().unwrap().len(), 0);

    let targets: serde_json::Value = serde_json::from_str(
        &swift_test_targets_json_impl(crate::options::test_json_arg(options)).unwrap(),
    )
    .unwrap();
    let rows = targets["testTargets"].as_array().unwrap();
    assert!(
        rows.iter().any(|row| row["target"] == "AcmeAppTests"),
        "{targets}"
    );
    assert!(
        rows.iter()
            .any(|row| row["command"].as_str().unwrap().contains("xcodebuild test")),
        "{targets}"
    );
    assert!(
        !rows.iter().any(|row| row["target"] == "AcmeUITests"),
        "{targets}"
    );
    assert_eq!(targets["warnings"].as_array().unwrap().len(), 0);
}

#[test]
fn swift_xcode_broken_surfaces_warnings_in_napi_reports() {
    let options = json!({
        "root": fixture_root("swift-xcode-broken"),
        "file": "ios/SampleTests.swift",
    })
    .to_string();
    for raw in [
        swift_importers_json_impl(crate::options::test_json_arg(options.clone())).unwrap(),
        swift_test_targets_json_impl(crate::options::test_json_arg(options)).unwrap(),
    ] {
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let warnings = json["warnings"].as_array().expect("warnings array");
        assert!(
            warnings.iter().any(|w| {
                w["type"] == "swift-xcode-incomplete"
                    && w["file"]
                        .as_str()
                        .is_some_and(|f| f.contains("Broken.xcodeproj/project.pbxproj"))
            }),
            "expected pbxproj warning: {json}"
        );
    }
}

#[test]
fn options_reject_unknown_fields() {
    let options = json!({ "root": ".", "bogus": true }).to_string();
    assert!(parse_options::<InfraOptions>(&options).is_err());
    assert!(parse_options::<SwiftOptions>(&options).is_err());
}

#[test]
fn skipped_sources_are_reported_by_infra() {
    let root = fixture_root("infra-skipped-outputs");
    let parse = |result: napi::Result<String>| {
        serde_json::from_str::<serde_json::Value>(&result.unwrap()).unwrap()
    };
    let outputs = parse(infra_outputs_json_impl(
        json!({"root": root, "moduleDir": "infra"}),
    ));
    assert_eq!(outputs["skipped_files"], json!(["infra/hidden.tf"]));
    assert_eq!(outputs["exports"].as_array().unwrap().len(), 1);
    assert_eq!(outputs["exports"][0]["name"], "visible");
    let control = parse(infra_outputs_json_impl(
        json!({"root": root, "moduleDir": "infra", "config": "control.yml"}),
    ));
    assert!(control.get("skipped_files").is_none());
    assert_eq!(control["exports"].as_array().unwrap().len(), 2);
    let refs = parse(infra_resource_refs_json_impl(
        json!({"root": root, "address": "aws_sqs_queue.mail", "includeSkipped": true}),
    ));
    assert_eq!(refs["skipped_files"], outputs["skipped_files"]);
    assert_eq!(refs["rows"][0]["address"], "output.visible");
    let tests = parse(infra_test_for_json_impl(
        json!({"root": root, "tfFile": "infra/hidden.tf", "includeSkipped": true}),
    ));
    assert_eq!(tests["skipped_files"], outputs["skipped_files"]);
    assert_eq!(tests["rows"], json!([]));
}

#[test]
fn skipped_sources_do_not_supply_queue_jobs() {
    let output = crate::dependencies_json_impl(json!({
        "root": fixture_root("queue-skipped-processors"), "files": ["producer.ts"], "relationships": ["queue"]
    })).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    let files = report["files"].to_string();
    assert!(
        files.contains("sms/processors.ts") && files.contains("sendCode"),
        "{report}"
    );
    assert!(
        !files.contains("email/processors.ts") && !files.contains("sendWelcome"),
        "{report}"
    );
    assert!(
        report["diagnostics"]
            .to_string()
            .contains("email/processors.ts"),
        "{report}"
    );
}
