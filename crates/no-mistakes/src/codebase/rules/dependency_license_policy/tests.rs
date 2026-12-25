use super::evaluate::evaluate_packages;
use super::input::PackageLicense;
use super::options::{compile, validate_rule, LicenseException, Options};
use super::*;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{load_v2_config, schema::RuleDef};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn fixture_dir(name: &str) -> PathBuf {
    repo_root()
        .join("test-cases/rules/dependency-license-policy/fixture")
        .join(name)
}

fn config_file(name: &str) -> PathBuf {
    repo_root()
        .join("test-cases/rules/dependency-license-policy/configs")
        .join(name)
}

fn rule_def(options: serde_json::Value) -> RuleDef {
    serde_json::from_value(serde_json::json!({
        "rule": RULE_ID,
        "scope": "repository",
        "options": options
    }))
    .unwrap()
}

fn pkg(name: &str, license: &str) -> PackageLicense {
    PackageLicense {
        name: name.to_owned(),
        versions: vec!["1.0.0".to_owned()],
        raw_license: license.to_owned(),
    }
}

#[test]
fn options_validation_accepts_valid_and_rejects_invalid_inputs() {
    assert!(validate_rule(&rule_def(serde_json::json!({
        "inputPath": "licenses.json",
        "deniedLicenseIds": ["UNLICENSED", "Unknown", ""],
        "deniedLicensePrefixes": ["GPL", "AGPL", "MPL"],
        "licenseAliases": {
            "Apache 2.0": "Apache-2.0",
            "Proprietary": "UNLICENSED"
        },
        "exceptions": [
            { "license": "MPL-2.0", "reason": "Approved globally" },
            { "license": "GPL-3.0-only", "packages": ["tool-a"], "reason": "Build-only CLI" },
            { "license": "", "packages": ["legacy-pkg"], "reason": "Verified MIT in repo" }
        ],
        "reportStaleExceptions": true
    })))
    .is_ok());

    for valid_format in ["pnpm", "npm-query", "yarn-table", "cyclonedx"] {
        assert!(
            validate_rule(&rule_def(serde_json::json!({
                "inputPath": "licenses.json",
                "inputFormat": valid_format
            })))
            .is_ok(),
            "{valid_format}"
        );
    }

    for invalid in [
        serde_json::json!({}),
        serde_json::json!({ "inputPath": "   " }),
        serde_json::json!({ "inputPath": "licenses.json", "inputFormat": "lockfile" }),
        serde_json::json!({ "inputPath": "licenses.json", "deniedLicensePrefixes": [""] }),
        serde_json::json!({ "inputPath": "licenses.json", "licenseAliases": { "A": "" } }),
        serde_json::json!({ "inputPath": "licenses.json", "licenseAliases": { "A": "NOT-A-VALID-SPDX ((" } }),
        serde_json::json!({
            "inputPath": "licenses.json",
            "exceptions": [{ "license": "MPL-2.0" }]
        }),
        serde_json::json!({
            "inputPath": "licenses.json",
            "exceptions": [{ "license": "MPL-2.0", "reason": "   " }]
        }),
        serde_json::json!({
            "inputPath": "licenses.json",
            "exceptions": [{ "license": "MPL-2.0", "packages": [], "reason": "empty list" }]
        }),
        serde_json::json!({
            "inputPath": "licenses.json",
            "exceptions": [{ "license": "MPL-2.0", "packages": [" "], "reason": "blank pkg" }]
        }),
        serde_json::json!({
            "inputPath": "licenses.json",
            "exceptions": [{ "license": "MPL-2.0", "reason": "ok", "extra": 1 }]
        }),
        serde_json::json!({ "inputPath": "licenses.json", "unknownField": true }),
    ] {
        assert!(
            validate_rule(&rule_def(invalid.clone())).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn spdx_or_and_prefix_and_id_evaluation() {
    let opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        input_format: options::LicenseInputFormat::Pnpm,
        denied_license_ids: vec!["UNLICENSED".to_owned(), "CC-BY-NC-4.0".to_owned()],
        denied_license_prefixes: vec!["GPL".to_owned(), "MPL".to_owned()],
        license_aliases: BTreeMap::from([("Apache 2.0".to_owned(), "Apache-2.0".to_owned())]),
        exceptions: vec![
            LicenseException {
                license: "MPL-2.0".to_owned(),
                packages: Some(vec!["and-excepted".to_owned()]),
                reason: "Reviewed by legal".to_owned(),
            },
            LicenseException {
                license: "GPL-3.0-only".to_owned(),
                packages: Some(vec!["or-already-ok".to_owned()]),
                reason: "Unneeded because MIT satisfies OR".to_owned(),
            },
        ],
        exact_exception_requirements: false,
        allow_deprecated_license_ids: false,
        reject_custom_license_references: false,
        report_stale_exceptions: true,
    })
    .unwrap();

    let packages = vec![
        pkg("ok-mit", "MIT"),
        pkg("or-already-ok", "(MIT OR GPL-3.0-only)"),
        pkg("or-both-denied", "(GPL-3.0-only OR MPL-2.0)"),
        pkg("and-denied", "(MIT AND GPL-2.0-or-later)"),
        pkg("and-excepted", "(MIT AND MPL-2.0)"),
        pkg("id-denied", "CC-BY-NC-4.0"),
        pkg("aliased-ok", "Apache 2.0"),
        pkg("lic-ref-ok", "LicenseRef-Internal"),
        pkg(
            "with-clause-denied",
            "GPL-3.0-only WITH Classpath-exception-2.0",
        ),
        PackageLicense {
            name: "no-version-denied".to_owned(),
            versions: Vec::new(),
            raw_license: "UNLICENSED".to_owned(),
        },
    ];

    let mut diag = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diag);
    let targets: Vec<&str> = diag
        .findings
        .iter()
        .filter_map(|f| f.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        vec![
            "or-both-denied",
            "and-denied",
            "id-denied",
            "with-clause-denied",
            "no-version-denied",
            "GPL-3.0-only",
        ]
    );
    assert!(diag
        .findings
        .last()
        .unwrap()
        .message
        .contains("stale license exception"));
}

#[test]
fn whole_expression_and_global_exceptions_and_stale_toggle() {
    let opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        input_format: options::LicenseInputFormat::Pnpm,
        denied_license_ids: vec!["UNLICENSED".to_owned()],
        denied_license_prefixes: vec!["GPL".to_owned()],
        license_aliases: BTreeMap::new(),
        exceptions: vec![
            LicenseException {
                license: "(GPL-3.0-only OR GPL-2.0-only)".to_owned(),
                packages: None,
                reason: "Approved dual-GPL tool".to_owned(),
            },
            LicenseException {
                license: "UNLICENSED".to_owned(),
                packages: Some(vec!["internal-pkg".to_owned()]),
                reason: "First-party workspace package".to_owned(),
            },
            LicenseException {
                license: "NonSpdxCustom".to_owned(),
                packages: Some(vec!["custom-pkg".to_owned()]),
                reason: "Reviewed custom terms".to_owned(),
            },
            LicenseException {
                license: "AGPL-3.0-only".to_owned(),
                packages: None,
                reason: "Unused global exception".to_owned(),
            },
        ],
        exact_exception_requirements: false,
        allow_deprecated_license_ids: false,
        reject_custom_license_references: false,
        report_stale_exceptions: false,
    })
    .unwrap();

    let packages = vec![
        pkg("gpl-tool", "(GPL-3.0-only OR GPL-2.0-only)"),
        pkg("internal-pkg", "UNLICENSED"),
        pkg("custom-pkg", "NonSpdxCustom"),
    ];

    let mut diag = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diag);
    assert!(diag.findings.is_empty(), "{:?}", diag.findings);
}

#[test]
fn saved_fixture_main_reports_expected_findings_and_stale_exceptions() {
    let root = fixture_dir("main");
    let config = load_v2_config(&root, Some(&config_file("default.yml"))).unwrap();
    let findings = check(&root, &config).unwrap();
    let targets: Vec<&str> = findings
        .iter()
        .filter_map(|f| f.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        vec![
            // The config file sorts before `licenses.json`.
            "SSPL-1.0",
            "aliased-to-denied",
            "blank-denied",
            "denied-unlicensed",
            "dual-and-denied",
            "dual-or-denied",
            "non-spdx-unparsed",
            "unknown-denied",
        ]
    );
}

#[test]
fn saved_fixture_clean_produces_no_findings() {
    let root = fixture_dir("clean");
    let config = load_v2_config(&root, Some(&config_file("advise.yml"))).unwrap();
    let findings = check(&root, &config).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn unanalyzable_missing_malformed_and_pnpm_error_follow_policy() {
    let main_root = fixture_dir("main");
    let missing_cfg = load_v2_config(&main_root, Some(&config_file("missing.yml"))).unwrap();
    let missing_findings = check(&main_root, &missing_cfg).unwrap();
    assert_eq!(missing_findings.len(), 1);
    assert_eq!(missing_findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(missing_findings[0]
        .message
        .contains("could not read license report"));

    let malformed_root = fixture_dir("malformed");
    let advise_cfg = load_v2_config(&malformed_root, Some(&config_file("advise.yml"))).unwrap();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let malformed =
        diagnostics_with_files_and_sources(&malformed_root, &advise_cfg, &[], &sources, false)
            .unwrap();
    assert!(malformed.findings.is_empty());
    assert_eq!(malformed.advisories.len(), 1);
    assert_eq!(
        malformed.advisories[0].target.as_deref(),
        Some("unanalyzable")
    );

    let pnpm_root = fixture_dir("pnpm-error");
    let pnpm_err =
        diagnostics_with_files_and_sources(&pnpm_root, &advise_cfg, &[], &sources, false).unwrap();
    assert!(pnpm_err.findings.is_empty());
    assert_eq!(pnpm_err.advisories.len(), 1);
    assert!(pnpm_err.advisories[0]
        .message
        .contains("could not parse pnpm licenses JSON"));

    let empty_root = fixture_dir("empty");
    let empty_err =
        diagnostics_with_files_and_sources(&empty_root, &advise_cfg, &[], &sources, false).unwrap();
    assert!(empty_err.findings.is_empty());
    assert_eq!(empty_err.advisories.len(), 1);
    assert!(empty_err.advisories[0].message.contains("empty input"));

    let missing_comma_root = fixture_dir("missing-comma");
    let missing_comma_err =
        diagnostics_with_files_and_sources(&missing_comma_root, &advise_cfg, &[], &sources, false)
            .unwrap();
    assert!(missing_comma_err.findings.is_empty());
    assert_eq!(missing_comma_err.advisories.len(), 1);
    assert!(missing_comma_err.advisories[0]
        .message
        .contains("could not parse pnpm licenses JSON"));
}

#[test]
fn custom_message_overrides_findings() {
    let root = fixture_dir("main");
    let mut config = load_v2_config(&root, Some(&config_file("missing.yml"))).unwrap();
    config.rules[0].message = Some("Custom license policy message".to_owned());
    let findings = check(&root, &config).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.starts_with("Custom license policy message: "));
}

#[test]
fn excluded_input_path_is_skipped() {
    let root = fixture_dir("main");
    let mut config = load_v2_config(&root, Some(&config_file("default.yml"))).unwrap();
    config.rules[0].exclude = vec!["licenses.json".to_owned()];
    let findings = check(&root, &config).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn jsonc_file_suppression_parses_and_suppresses_findings() {
    let root = fixture_dir("suppressed");
    let config = load_v2_config(&root, Some(&config_file("advise.yml"))).unwrap();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let diag = diagnostics_with_files_and_sources(&root, &config, &[], &sources, false).unwrap();
    assert!(diag.findings.is_empty(), "{:?}", diag.findings);
    assert!(diag.advisories.is_empty(), "{:?}", diag.advisories);
}

#[test]
fn explicit_input_path_outside_root_and_in_skip_dir_is_still_evaluated() {
    let clean_root = fixture_dir("clean");
    let external_report = fixture_dir("main").join("licenses.json");
    let mut config = load_v2_config(&clean_root, Some(&config_file("default.yml"))).unwrap();
    config.rules[0].options["inputPath"] =
        serde_yaml::Value::String(external_report.to_string_lossy().into_owned());
    let external_findings = check(&clean_root, &config).unwrap();
    assert_eq!(external_findings.len(), 8);

    config.rules[0].options["inputPath"] =
        serde_yaml::Value::String("../main/licenses.json".to_owned());
    let relative_external_findings = check(&clean_root, &config).unwrap();
    assert_eq!(relative_external_findings.len(), 8);

    let parent_root = repo_root().join("test-cases/rules/dependency-license-policy/fixture");
    let mut skip_config = load_v2_config(&parent_root, Some(&config_file("default.yml"))).unwrap();
    skip_config
        .filesystem
        .skip_directories
        .push("main".to_owned());
    skip_config.rules[0].options["inputPath"] =
        serde_yaml::Value::String("main/licenses.json".to_owned());
    let skip_findings = check(&parent_root, &skip_config).unwrap();
    assert_eq!(skip_findings.len(), 8);
}

#[test]
fn custom_reference_rejection_is_opt_in_and_requires_whole_expression_exceptions() {
    let packages = [pkg("mixed", "LicenseRef-acme OR MIT")];
    let mut opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        exceptions: vec![LicenseException {
            license: "LicenseRef-acme".to_owned(),
            packages: None,
            reason: "Approved only as a standalone license".to_owned(),
        }],
        report_stale_exceptions: false,
        ..Options::default()
    })
    .unwrap();
    let mut diagnostics = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diagnostics);
    assert!(diagnostics.findings.is_empty());

    opts.reject_custom_license_references = true;
    evaluate_packages("licenses.json", &packages, &opts, &mut diagnostics);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("mixed"));
}

#[test]
fn exact_exceptions_preserve_modifiers_and_legacy_ids_still_obey_denials() {
    let root = fixture_dir("requirements");
    let config = load_v2_config(&root, Some(&config_file("requirements.yml"))).unwrap();
    let findings = check(&root, &config).unwrap();
    let mut targets: Vec<_> = findings
        .iter()
        .map(|f| f.target.as_deref().unwrap())
        .collect();
    targets.sort_unstable();
    assert_eq!(
        targets,
        ["MPL-2.0", "custom", "denied", "nested", "plus", "with"]
    );
    assert!(findings
        .iter()
        .any(|f| f.target.as_deref() == Some("denied")
            && f.message.contains("denied license expression")));
}

#[test]
fn defaults_reject_deprecated_ids_and_allow_base_license_exceptions() {
    let opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        denied_license_ids: vec!["MPL-2.0".to_owned()],
        exceptions: vec![LicenseException {
            license: "MPL-2.0".to_owned(),
            packages: None,
            reason: "Approved license family".to_owned(),
        }],
        ..Options::default()
    })
    .unwrap();
    let mut diagnostics = AnalysisDiagnostics::default();
    evaluate_packages(
        "licenses.json",
        &[pkg("base", "MPL-2.0+"), pkg("legacy", "MIT OR GPL-3.0")],
        &opts,
        &mut diagnostics,
    );
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("legacy"));
}

#[test]
fn legacy_gnu_exceptions_do_not_waive_only_or_with_requirements() {
    let mut opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        denied_license_prefixes: vec!["GPL".to_owned()],
        allow_deprecated_license_ids: true,
        exact_exception_requirements: true,
        exceptions: vec![LicenseException {
            license: "GPL-3.0+".to_owned(),
            packages: None,
            reason: "Approved later versions".to_owned(),
        }],
        ..Options::default()
    })
    .unwrap();
    let packages = [
        pkg("only", "MIT AND GPL-3.0-only"),
        pkg("with", "MIT AND GPL-3.0+ WITH Classpath-exception-2.0"),
        pkg("later", "MIT AND GPL-3.0+"),
        pkg("modern", "MIT AND GPL-3.0-or-later"),
        pkg("postfix", "GPL-3.0-only+"),
    ];
    let mut diagnostics = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diagnostics);
    let targets: Vec<_> = diagnostics
        .findings
        .iter()
        .map(|f| f.target.as_deref().unwrap())
        .collect();
    assert_eq!(targets, ["only", "with", "modern", "postfix"]);

    opts.exact_exception_requirements = false;
    let mut diagnostics = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diagnostics);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("only"));
}

#[test]
fn only_prefix_does_not_deny_later_versions_via_a_synthetic_spelling() {
    let opts = compile(Options {
        input_path: "licenses.json".to_owned(),
        denied_license_prefixes: vec!["GPL-3.0-only".to_owned()],
        allow_deprecated_license_ids: true,
        ..Options::default()
    })
    .unwrap();
    let packages = [
        pkg("only", "GPL-3.0-only"),
        pkg("later", "GPL-3.0-or-later"),
        pkg("legacy", "GPL-3.0+"),
    ];
    let mut diagnostics = AnalysisDiagnostics::default();
    evaluate_packages("licenses.json", &packages, &opts, &mut diagnostics);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("only"));
}
