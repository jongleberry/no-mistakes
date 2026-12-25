use super::{check_with_files, diagnostics_with_files};
use std::path::PathBuf;

#[test]
fn reports_invalid_options_unreadable_csp_files_and_unanalyzable_modes() {
    let errors_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/errors");
    let load = |f| crate::config::v2::load_v2_config_with_path(&errors_root, Some(&errors_root.join(f)));
    for (cfg_name, expected) in [
        ("unknown-option.yml", "bogusOption"),
        ("empty-csp-files.yml", "requires non-empty options.cspFiles"),
        ("blank-csp-file.yml", "must be nonempty paths"),
        ("invalid-self-origin.yml", "must be a valid origin"),
    ] {
        let err = load(cfg_name).unwrap_err();
        assert!(err.to_string().contains(expected), "{cfg_name}: {err}");
    }
    for (cfg_name, expected) in [
        ("missing-csp-text.yml", "failed to read CSP file"),
        ("empty-csp-directives.yml", "no static CSP directives found"),
        ("broken-ts-csp.yml", "Repair the CSP file"),
    ] {
        let err = check_with_files(&errors_root, &load(cfg_name).unwrap().0, &[]).unwrap_err();
        assert!(err.to_string().contains(expected), "{cfg_name}: {err}");
    }

    let report_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/report");
    let default_off = crate::config::v2::load_v2_config_with_path(
        &report_root,
        Some(&report_root.join("default-off.yml")),
    )
    .unwrap()
    .0;
    assert!(check_with_files(&report_root, &default_off, &[])
        .unwrap()
        .is_empty());

    let enabled = crate::config::v2::load_v2_config_with_path(
        &report_root,
        Some(&report_root.join(".no-mistakes.yml")),
    )
    .unwrap()
    .0;
    let files = vec![
        report_root.join("src/csp.ts"),
        report_root.join("src/violations.tsx"),
        report_root.join("src/valid.tsx"),
    ];
    let findings = check_with_files(&report_root, &enabled, &files).unwrap();
    assert_eq!(findings.len(), 7);

    let sources = crate::codebase::rules::source_store_for_files(&files);
    assert!(super::check_prepared(&report_root, &enabled, &files, None, &sources, None).is_err());

    let unanalyzable_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/unanalyzable-and-urls");
    let u_files = vec![
        unanalyzable_root.join("src/csp.ts"),
        unanalyzable_root.join("src/page.tsx"),
    ];
    let advise_cfg = crate::config::v2::load_v2_config_with_path(
        &unanalyzable_root,
        Some(&unanalyzable_root.join("advise.yml")),
    )
    .unwrap()
    .0;
    let diag = diagnostics_with_files(&unanalyzable_root, &advise_cfg, &u_files).unwrap();
    assert_eq!(diag.findings.len(), 2);
    assert_eq!(diag.advisories.len(), 9);
    assert!(diag
        .advisories
        .iter()
        .all(|item| item.target.as_deref() == Some("unanalyzable")));

    let mut plan_a = crate::codebase::check_facts::CheckFactPlan::default();
    let plan_b = crate::codebase::check_facts::CheckFactPlan {
        csp_allowed_origins_paths: std::sync::Arc::new(
            [report_root.join("src/valid.tsx")].into_iter().collect(),
        ),
        ..Default::default()
    };
    plan_a.include(plan_b);
    assert!(plan_a
        .csp_allowed_origins_paths
        .contains(&report_root.join("src/valid.tsx")));
}

#[test]
fn covers_bare_arrays_binary_concat_and_expression_edge_cases() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/js-policy-forms");
    for (cfg_name, csp_file) in [
        ("disjoint.yml", "src/bare-disjoint.ts"),
        ("overlap.yml", "src/bare-overlap.ts"),
        ("concat.yml", "src/concat.ts"),
    ] {
        let cfg = crate::config::v2::load_v2_config_with_path(&root, Some(&root.join(cfg_name)))
            .unwrap()
            .0;
        let files = vec![root.join(csp_file), root.join("src/page.tsx")];
        let diag = diagnostics_with_files(&root, &cfg, &files).unwrap();
        assert!(
            diag.findings
                .iter()
                .any(|f| f.message.contains("https://dev.example.com")),
            "{cfg_name}: expected dev.example.com violation, got {:?}",
            diag.findings
        );
        assert!(
            !diag
                .findings
                .iter()
                .any(|f| f.message.contains("script-src")
                    && f.message.contains("https://shared.example.com")),
            "{cfg_name}: shared.example.com should be allowed for script-src, got {:?}",
            diag.findings
        );
        assert_eq!(
            diag.advisories.len(),
            4,
            "{cfg_name}: expected 4 advisories, got {:?}",
            diag.advisories
        );
    }

    let errors_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/errors");
    let broken_target_cfg = crate::config::v2::load_v2_config_with_path(
        &errors_root,
        Some(&errors_root.join("broken-target.yml")),
    )
    .unwrap()
    .0;
    let broken_findings = check_with_files(
        &errors_root,
        &broken_target_cfg,
        &[errors_root.join("broken.ts")],
    )
    .unwrap();
    assert_eq!(broken_findings.len(), 1);
    assert_eq!(broken_findings[0].file, "broken.ts");
    assert_eq!(broken_findings[0].line, 1);
    assert_eq!(broken_findings[0].target.as_deref(), Some("unanalyzable"));

    let parse_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/parse-error-target");
    let parse_files = vec![
        parse_root.join("src/csp.ts"),
        parse_root.join("src/broken.ts"),
    ];
    let advise_parse_cfg = crate::config::v2::load_v2_config_with_path(
        &parse_root,
        Some(&parse_root.join("advise.yml")),
    )
    .unwrap()
    .0;
    let advise_parse =
        diagnostics_with_files(&parse_root, &advise_parse_cfg, &parse_files).unwrap();
    assert!(advise_parse.findings.is_empty());
    assert_eq!(advise_parse.advisories.len(), 1);
    assert_eq!(
        advise_parse.advisories[0].target.as_deref(),
        Some("unanalyzable")
    );

    let ignore_parse_cfg = crate::config::v2::load_v2_config_with_path(
        &parse_root,
        Some(&parse_root.join("ignore.yml")),
    )
    .unwrap()
    .0;
    let ignore_parse =
        diagnostics_with_files(&parse_root, &ignore_parse_cfg, &parse_files).unwrap();
    assert!(ignore_parse.findings.is_empty());
    assert!(ignore_parse.advisories.is_empty());

    let headers_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/csp-allowed-origins/fixture/headers-text");
    let headers_cfg = crate::config::v2::load_v2_config_with_path(
        &headers_root,
        Some(&headers_root.join(".no-mistakes.yml")),
    )
    .unwrap()
    .0;
    let header_files = vec![headers_root.join("src/page.tsx")];
    let header_sources = crate::codebase::rules::source_store_for_files(&header_files);
    assert!(super::check_prepared(
        &headers_root,
        &headers_cfg,
        &header_files,
        None,
        &header_sources,
        None
    )
    .is_err());

    let mut custom_cfg =
        crate::config::v2::load_v2_config_with_path(&root, Some(&root.join("concat.yml")))
            .unwrap()
            .0;
    custom_cfg.rules[0].message = Some("Custom CSP hint".into());
    let custom_files = vec![root.join("src/concat.ts"), root.join("src/page.tsx")];
    let custom_diag = diagnostics_with_files(&root, &custom_cfg, &custom_files).unwrap();
    assert!(custom_diag
        .findings
        .iter()
        .chain(&custom_diag.advisories)
        .all(|item| item.message.starts_with("Custom CSP hint: ")));
}

mod dynamic_policies;
mod option_validation;
mod options_apply;
