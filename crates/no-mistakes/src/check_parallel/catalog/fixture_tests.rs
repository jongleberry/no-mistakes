use super::*;
use serde::Deserialize;
use std::{path::PathBuf, time::Duration};

#[derive(Deserialize)]
struct Diagnostics {
    warning: String,
    error: String,
    finding: String,
}

fn fixture() -> (NoMistakesConfig, [Diagnostics; 2]) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let config =
        no_mistakes::config::v2::load_v2_config(&root, Some(&root.join("saved.yml"))).unwrap();
    let cases = serde_json::from_str(
        &std::fs::read_to_string(root.join("alternate-diagnostics.json")).unwrap(),
    )
    .unwrap();
    (config, cases)
}

fn task(diagnostics: &Diagnostics) -> CheckTask<Vec<RuleFinding>> {
    CheckTask {
        findings: vec![RuleFinding {
            rule: "postgres-column-naming".into(),
            file: "<postgres-schema>".into(),
            line: 1,
            message: diagnostics.finding.clone(),
            import: None,
            target: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }],
        react_suppression_targets: Vec::new(),
        pre_suppressed: Vec::new(),
        suppression_sources: Vec::new(),
        advisories: Vec::new(),
        analysis_warnings: Vec::new(),
        warning: Some(diagnostics.warning.clone()),
        duration: Duration::ZERO,
    }
}

#[test]
fn catalog_alternate_preserves_diagnostics_from_both_projections() {
    let (config, [sql, database]) = fixture();
    let mut primary = Ok(task(&sql));
    append_alternate(&mut primary, Ok(task(&database)), &config);
    let result = primary.unwrap();
    assert_eq!(
        result.warning.unwrap(),
        format!("{}\n{}", sql.warning, database.warning)
    );
    assert_eq!(
        result
            .findings
            .into_iter()
            .map(|finding| finding.message)
            .collect::<Vec<_>>(),
        [
            format!("[sql] {}", sql.finding),
            format!("[database] {}", database.finding)
        ]
    );
}

#[test]
fn catalog_alternate_propagates_the_first_projection_failure() {
    let (config, [sql, database]) = fixture();
    let mut primary = Err(anyhow::Error::msg(sql.error.clone()));
    append_alternate(
        &mut primary,
        Err(anyhow::Error::msg(database.error.clone())),
        &config,
    );
    assert_eq!(primary.err().unwrap().to_string(), sql.error);

    let mut primary = Ok(task(&sql));
    append_alternate(
        &mut primary,
        Err(anyhow::Error::msg(database.error.clone())),
        &config,
    );
    assert_eq!(primary.err().unwrap().to_string(), database.error);
}

#[test]
fn schema_gap_merge_keeps_duplicate_findings_with_distinct_suppression_sources() {
    let finding = RuleFinding {
        rule: "postgres-column-naming".into(),
        file: "01.sql".into(),
        line: 2,
        message: "same finding".into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let mut task = CheckTask {
        findings: vec![finding.clone(), finding.clone()],
        react_suppression_targets: Vec::new(),
        pre_suppressed: Vec::new(),
        suppression_sources: vec![Some("one".into()), Some("two".into())],
        advisories: Vec::new(),
        analysis_warnings: Vec::new(),
        warning: None,
        duration: Duration::ZERO,
    };
    let gap = RuleFinding {
        file: "02.sql".into(),
        message: "schema gap".into(),
        ..finding
    };

    merge_schema_gap_findings(&mut task, vec![gap]);

    assert_eq!(
        task.findings
            .iter()
            .filter(|finding| finding.message == "same finding")
            .count(),
        2
    );
    assert!(task
        .findings
        .iter()
        .any(|finding| finding.message == "schema gap"));
}
