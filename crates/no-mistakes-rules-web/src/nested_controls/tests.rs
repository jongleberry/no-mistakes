use super::*;
use no_mistakes_core::codebase::check_facts::{CheckFactPlan, CheckFileFacts};
use no_mistakes_core::codebase::rules::analysis_policy::unanalyzable_or_advise;
use no_mistakes_core::codebase::rules::nested_controls::{check_with_files, required_files};
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::config::v2::Unanalyzable;
use std::collections::BTreeSet;
use std::sync::Arc;

fn fixture_root() -> PathBuf {
    crate::test_support::ensure_installed();
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links/fixture"),
    )
}

#[test]
fn native_control_nesting_merges_disjoint_fact_demands() {
    let root = fixture_root();
    let actions = root.join("actions.tsx");
    let variants = root.join("variants.jsx");
    let files = vec![actions.clone(), variants.clone()];
    let sources = source_store_for_files(&files);
    let mut plan = CheckFactPlan {
        nested_control_paths: Arc::new(BTreeSet::from([actions.clone()])),
        ..Default::default()
    };
    plan.include(CheckFactPlan {
        nested_control_paths: Arc::new(BTreeSet::from([variants.clone()])),
        ..Default::default()
    });

    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    let actions_diag = check_file(
        &root,
        &actions,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .unwrap();
    assert_eq!(actions_diag.findings.len(), 1);
    let variants_report = check_file(
        &root,
        &variants,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .unwrap();
    let definite = variants_report
        .findings
        .iter()
        .filter(|finding| finding.target.is_none())
        .count();
    let unanalyzable = variants_report
        .findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .count();
    assert_eq!(definite, 8);
    assert_eq!(unanalyzable, 12);

    let variants_advise = check_file(
        &root,
        &variants,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Advise,
        false,
    )
    .unwrap();
    assert_eq!(variants_advise.findings.len(), 8);
    assert_eq!(variants_advise.advisories.len(), 12);

    let variants_ignore = check_file(
        &root,
        &variants,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Ignore,
        false,
    )
    .unwrap();
    assert_eq!(variants_ignore.findings.len(), 8);
    assert!(variants_ignore.advisories.is_empty());
}

#[test]
fn native_control_nesting_defaults_unanalyzable_to_advise_and_inherits_top_level() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-nested-buttons-and-links");
    let root = fixture_root();
    let mut config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/check.yml")),
    )
    .unwrap();
    assert_eq!(
        unanalyzable_or_advise(&config, &config.rules[0]).unwrap(),
        Unanalyzable::Advise,
    );
    config.unanalyzable = Some(Unanalyzable::Report);
    assert_eq!(
        unanalyzable_or_advise(&config, &config.rules[0]).unwrap(),
        Unanalyzable::Report,
    );
}

#[test]
fn native_control_nesting_distinguishes_missing_file_and_missing_rule_facts() {
    let root = fixture_root();
    let path = root.join("actions.tsx");
    let sources = source_store_for_files(std::slice::from_ref(&path));
    let mut facts = CheckFactMap::default();

    let absent_file = check_file(
        &root,
        &path,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .err()
    .unwrap();
    assert_eq!(
        absent_file.to_string(),
        format!("{RULE_ID}: missing prepared JSX facts for actions.tsx"),
    );

    facts
        .ts
        .insert(path.clone(), Arc::new(CheckFileFacts::default()));
    let absent_rule = check_file(
        &root,
        &path,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .err()
    .unwrap();
    assert_eq!(
        absent_rule.to_string(),
        format!("{RULE_ID}: missing prepared nesting facts for actions.tsx"),
    );
}

#[test]
fn native_control_nesting_handles_clean_bare_children_and_nested_spread() {
    crate::test_support::ensure_installed();
    let fixture_dir = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links"),
    );
    let clean = fixture_dir.join("fixture/clean.jsx");
    let edge = fixture_dir.join("edge-cases/children-and-spread.jsx");
    let files = vec![clean.clone(), edge.clone()];
    let sources = source_store_for_files(&files);
    let plan = CheckFactPlan {
        nested_control_paths: Arc::new(BTreeSet::from([clean.clone(), edge.clone()])),
        ..Default::default()
    };
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &fixture_dir,
            files,
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );

    let clean_diag = check_file(
        &fixture_dir,
        &clean,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .unwrap();
    assert!(clean_diag.findings.is_empty(), "{:?}", clean_diag.findings);
    assert!(
        clean_diag.advisories.is_empty(),
        "{:?}",
        clean_diag.advisories
    );

    let edge_diag = check_file(
        &fixture_dir,
        &edge,
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Report,
        false,
    )
    .unwrap();
    let lines: Vec<usize> = edge_diag.findings.iter().map(|f| f.line).collect();
    assert_eq!(lines, vec![4, 7, 11], "{:?}", edge_diag.findings);
    assert!(
        edge_diag
            .findings
            .iter()
            .all(|finding| finding.target.is_none()),
        "{:?}",
        edge_diag.findings
    );
    assert!(
        edge_diag.advisories.is_empty(),
        "{:?}",
        edge_diag.advisories
    );
}

#[test]
fn native_control_nesting_propagates_parse_errors_invalid_options_and_custom_messages() {
    crate::test_support::ensure_installed();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-nested-buttons-and-links");
    let parse_root =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture.join("parse-error"));
    let parse_cfg = no_mistakes_core::config::v2::load_v2_config(
        &parse_root,
        Some(&fixture.join("configs/parse-error.yml")),
    )
    .unwrap();
    let disabled = parse_root.join("a-disabled.tsx");
    let broken = parse_root.join("broken.tsx");
    assert!(
        check_with_files(&parse_root, &parse_cfg, std::slice::from_ref(&disabled))
            .unwrap()
            .is_empty()
    );
    let parse_err = check_with_files(&parse_root, &parse_cfg, &[disabled, broken])
        .err()
        .unwrap();
    assert!(
        parse_err.to_string().contains("Repair the JSX"),
        "{parse_err}"
    );

    let root = fixture_root();
    let actions = root.join("actions.tsx");
    let files = vec![actions.clone()];
    let sources = source_store_for_files(&files);
    let mut cfg = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/check.yml")),
    )
    .unwrap();
    assert!(
        diagnostics_with_graph(&root, &cfg, &files, (None, None), &sources, None, true).is_err()
    );

    cfg.rules[0].message = Some("custom nesting hint".into());
    let custom = check_with_files(&root, &cfg, &files).unwrap();
    assert_eq!(custom.len(), 1);
    assert!(custom[0].message.starts_with("custom nesting hint: "));

    cfg.rules[0].options = serde_yaml::from_str("unanalyzable: bogus").unwrap();
    assert!(
        diagnostics_with_graph(&root, &cfg, &files, (None, None), &sources, None, false).is_err()
    );
}

#[test]
fn without_a_graph_only_same_file_uses_are_followed() {
    crate::test_support::ensure_installed();
    let fixture = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links"),
    );
    let root = fixture.join("shared-components");
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/check.yml")),
    )
    .unwrap();
    let files: Vec<PathBuf> = [
        "pages/bad.tsx",
        "pages/local.tsx",
        "ui/action-button.tsx",
        "ui/index.ts",
        "ui/primary.tsx",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect();
    let findings = check_with_files(&root, &config, &files).unwrap();
    let locations: Vec<(&str, usize)> = findings
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(locations, [("pages/bad.tsx", 51), ("pages/local.tsx", 22)]);

    let sources = source_store_for_files(&files);
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files.clone(),
            Vec::new(),
            CheckFactPlan {
                nested_control_paths: required_files(&config, &files).unwrap(),
                ..Default::default()
            },
            None,
            Arc::clone(&sources),
        );
    let report = check_file(
        &root,
        &root.join("ui/action-button.tsx"),
        Some(&Link::new(&facts, None, None)),
        &sources,
        None,
        Unanalyzable::Advise,
        false,
    )
    .unwrap();
    assert!(
        !report.advisories.is_empty(),
        "an exported component keeps its advisory when its uses cannot be followed"
    );
}

#[test]
fn supplemental_nested_controls_preserve_their_scoped_facts() {
    let root = fixture_root();
    let jsx = root.join("variants.jsx");
    let sources = Arc::new(SourceStore::new(Arc::new(
        no_mistakes_core::codebase::ts_source::FileInventory::from_paths(std::slice::from_ref(
            &jsx,
        )),
    )));
    let plan = CheckFactPlan {
        nested_control_paths: Arc::new([jsx.clone()].into_iter().collect()),
        ..Default::default()
    };
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_supplemental_call_sites(
            &AnalysisSession::disabled(),
            &root,
            (Vec::new(), Vec::new()),
            Vec::new(),
            plan,
            None,
            sources,
        );
    let locations = facts
        .ts
        .get(&jsx)
        .and_then(|file| file.nested_controls.as_deref())
        .and_then(|payload| payload.downcast_ref::<extract::FileControls>())
        .expect("supplemental nested-control facts");
    assert!(locations
        .locations
        .iter()
        .any(|location| location.line == 9));
    assert_eq!(facts.stats.files_parsed, 1);
    assert!(facts.files().is_empty());
    assert!(facts.graph_file_universe().is_empty());
}
