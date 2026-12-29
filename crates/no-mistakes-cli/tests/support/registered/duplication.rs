use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use crate::codebase::rules::complexity::required_files;
use crate::codebase::rules::duplication::{
    add_demands, check_with_files, diagnostics_with_files, prepare::Pass, DuplicationLanguage,
    RULE_ID,
};
use crate::codebase::rules::source_store_for_files;
use crate::config::v2::NoMistakesConfig;
use crate::registration::quality::metrics::duplication::evaluate_application;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn duplication_and_complexity_share_scoped_parser_tokens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project")
        .canonicalize()
        .unwrap();
    let files = ["src/send.ts", "src/refund.ts"].map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let paths = required_files(&root, &config, &files, None).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        Vec::new(),
        CheckFactPlan {
            imports: true,
            complexity_paths: paths,
            ..Default::default()
        },
        None,
        source_store_for_files(&files),
    );
    assert_eq!(facts.stats.files_parsed, files.len());
    for file in files {
        let facts = &facts.ts[&file];
        assert!(facts
            .complexity
            .standard
            .as_ref()
            .is_some_and(|values| !values.is_empty()));
        assert!(facts
            .complexity
            .duplication
            .as_ref()
            .is_some_and(|tokens| !tokens.is_empty()));
    }
}

#[test]
fn standalone_duplication_applies_the_saved_baseline() {
    let root = fixture_root();
    let files = ["src/send.ts", "src/refund.ts"].map(|file| root.join(file));
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("baseline.yml"))).unwrap();
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
    let without_baseline = crate::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check_with_files(&root, &without_baseline, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "src/refund.ts");
}

#[test]
fn missing_prepared_tokens_report_unsuppressed_sources() {
    let root = fixture_root();
    let files = ["src/send.ts", "prepared/suppressed.ts"].map(|file| root.join(file));
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("missing-prepared.yml"))).unwrap();
    let sources = source_store_for_files(&files);
    let rule = config
        .rule_applications(RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let result = evaluate_application(
        &root,
        &config,
        &files,
        &Pass::new(None),
        &sources,
        None,
        rule,
    )
    .unwrap();
    assert_eq!(result.findings.len(), 1, "{:?}", result.findings);
    assert_eq!(result.findings[0].file, "src/send.ts");
    assert!(result.findings[0]
        .message
        .contains("prepared tokens are unavailable"));
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project")
        .canonicalize()
        .unwrap()
}

#[test]
fn missing_duplication_baseline_names_the_file() {
    let root = fixture_root();
    let files = [root.join("src/send.ts")];
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("missing-baseline.yml"))).unwrap();
    let error = check_with_files(&root, &config, &files).unwrap_err();
    assert!(format!("{error:#}").contains("missing-baseline.json"));
}

#[test]
fn duplication_reports_errors_from_direct_rule_applications() {
    let root = fixture_root();
    let files = [root.join("src/send.ts")];
    let raw = std::fs::read_to_string(root.join("invalid-applications.yml")).unwrap();
    let config: NoMistakesConfig = serde_yaml::from_str(&raw).unwrap();
    let sources = source_store_for_files(&files);
    let expected = [
        "glob",
        "minTokens",
        "minTokens",
        "duplication threshold paths",
        "duplicate",
    ];
    let rules = config.rule_applications(RULE_ID);
    assert_eq!(rules.len(), expected.len());
    for (rule, detail) in rules.into_iter().zip(expected) {
        let error = evaluate_application(
            &root,
            &config,
            &files,
            &Pass::new(None),
            &sources,
            None,
            rule,
        )
        .err()
        .expect("invalid application should fail");
        assert!(format!("{error:#}").contains(detail), "{error:#}");
    }
    assert!(add_demands(&root, &config, &files, &mut BTreeMap::new()).is_err());
}

#[test]
fn standalone_duplication_retains_suppression_provenance() {
    let root = fixture_root().with_file_name("suppression");
    let files = ["src/a-visible.ts", "src/z-suppressed.ts"].map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let result = diagnostics_with_files(&root, &config, &files).unwrap();
    assert!(result.findings.is_empty(), "{:?}", result.findings);
    assert_eq!(result.suppressed.len(), 1, "{:?}", result.suppressed);
    assert_eq!(result.suppressed[0].source_file, "src/z-suppressed.ts");
}

#[test]
fn duplication_shares_rust_tokens_across_applications_until_the_pass_ends() {
    let root = fixture_root().with_file_name("languages").join("rust");
    let files = ["src/original.rs", "src/clone.rs"].map(|file| root.join(file));
    let sources = source_store_for_files(&files);
    let pass = Pass::new(None);
    let source = sources.read_source_path(&files[0]).unwrap();
    let first = pass
        .tokens(&sources, &files[0], DuplicationLanguage::Rust, &source)
        .unwrap();
    let second = pass
        .tokens(&sources, &files[0], DuplicationLanguage::Rust, &source)
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    let retained = Arc::downgrade(&first);
    drop((first, second));
    assert_eq!(sources.physical_read_count(), 1);

    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let rule = config
        .rule_applications(RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let run_one =
        evaluate_application(&root, &config, &files, &pass, &sources, None, rule).unwrap();
    let run_two =
        evaluate_application(&root, &config, &files, &pass, &sources, None, rule).unwrap();
    assert_eq!(run_one.findings.len(), 1);
    assert_eq!(run_one.findings, run_two.findings);
    assert!(retained.upgrade().is_some());
    drop(pass);
    assert!(retained.upgrade().is_none());
    assert_eq!(sources.physical_read_count(), 2);
}
