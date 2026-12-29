use super::*;

#[test]
fn timing_metadata_omits_unknown_check_runner_labels() {
    assert_eq!(
        timing_metadata("parse_extract", true),
        Some((
            "facts.prepare",
            no_mistakes::diagnostics::TimingKind::Serial
        ))
    );
    assert_eq!(
        timing_metadata("parse_extract", false),
        Some(("parse", no_mistakes::diagnostics::TimingKind::Serial))
    );
    assert_eq!(
        timing_metadata("queues", false),
        Some((
            "analysis.queues",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ))
    );
    assert_eq!(timing_metadata("not-a-check-timing", false), None);
}

#[test]
fn cli_check_surfaces_precise_invalid_rule_option_type() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/invalid-rule-options");
    let error = run(CheckArgs {
        root,
        config: None,
        tsconfig: None,
        effort: None,
        files: Vec::new(),
        only: Vec::new(),
        skip: Vec::new(),
        format: CheckFormat::Human,
        json: false,
        include_suppressed: false,
        include_runner_config_deadlines: false,
        transfer: None,
        write_baseline: false,
        allow_growth: false,
        include_sql_verdicts: false,
        connection_env: None,
        catalog_conflicts: Default::default(),
        catalog_conflict_treatment: Default::default(),
        base: None,
        timings: false,
        verbose_timings: false,
    })
    .expect_err("invalid configured rule options must fail the CLI check");
    let message = format!("{error:#}");

    assert!(message.contains(
        "invalid options for rule `postgres-no-add-column` application `strict SQL migrations`"
    ));
    assert!(message.contains("options.sqlInclude"));
    assert!(message.contains("boolean"));
    assert!(message.contains("expected a sequence"));
}

#[test]
fn effort_partner_warnings_are_non_failing_without_changing_old_warnings() {
    let mut results = check_runner::empty_results([None]);
    results
        .warnings
        .push("missing partner; falling back to max".into());
    results.analysis_warning_count = 1;
    assert!(!has_failures(&results));
    results.warnings.push("existing domain warning".into());
    assert!(has_failures(&results));
}

#[test]
fn incomplete_fact_extraction_fails_without_ordinary_findings() {
    let mut results = check_runner::empty_results([None]);
    assert!(!has_failures(&results));
    results
        .incomplete
        .push(no_mistakes::codebase::check_outcome::CheckFailure::new(
            "fact-extraction",
            "fact extraction panicked for first.ts: injected fact extraction failure",
        ));
    assert!(has_failures(&results));
}

#[test]
fn check_baseline_write_requires_the_flag() {
    use crate::cli_entry::{Cli, Command};
    use clap::Parser;

    let default = Cli::try_parse_from(["no-mistakes", "check"]).unwrap();
    let write = Cli::try_parse_from(["no-mistakes", "check", "--write-baseline"]).unwrap();
    let growth =
        Cli::try_parse_from(["no-mistakes", "check", "--write-baseline", "--allow-growth"])
            .unwrap();
    assert!(
        matches!(default.command, Command::Check(args) if !args.write_baseline && !args.allow_growth)
    );
    assert!(
        matches!(write.command, Command::Check(args) if args.write_baseline && !args.allow_growth)
    );
    assert!(
        matches!(growth.command, Command::Check(args) if args.write_baseline && args.allow_growth)
    );
    let Err(rejected) = Cli::try_parse_from(["no-mistakes", "check", "--allow-growth"]) else {
        panic!("--allow-growth must require --write-baseline");
    };
    assert!(
        rejected.to_string().contains("--write-baseline"),
        "{rejected}"
    );
}

#[test]
fn github_annotations_escape_data_and_properties() {
    let finding =
        |file: &str, rule: &str, message: &str| no_mistakes::codebase::rules::RuleFinding {
            rule: rule.into(),
            file: file.into(),
            line: 7,
            message: message.into(),
            import: None,
            target: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
    let mut results = check_runner::empty_results([None]);
    results
        .rules
        .push(finding("a,b:c.ts", "r:1", "100%\r\nnext: ::x"));
    results.advisories.push(finding("d.ts", "adv", "soft"));
    results.advisories.push(finding("e.sql", "adv", "dup"));
    results.advisories.push(finding("e.sql", "adv", "kept"));
    let site = |message: Option<&str>, line: usize| no_mistakes::check_ratchet::BaselineSite {
        complexity_symbol: None,
        diagnostic_file: None,
        kind: "unanalyzable".into(),
        file: "e.sql".into(),
        line: Some(line),
        fingerprint: String::new(),
        legacy_fingerprints: Vec::new(),
        exemption: None,
        message: message.map(str::to_owned),
        analysis_profiles: Default::default(),
    };
    results.baseline_ratchet = Some(no_mistakes::check_ratchet::BaselineReport {
        new: vec![
            site(Some("opaque"), 3),
            site(None, 3),
            site(Some("dup"), 7),
            site(Some("other"), 7),
        ],
        stale: vec![no_mistakes::check_ratchet::BaselineEntry {
            kind: "unproven-query".into(),
            file: "f.sql".into(),
            fingerprint: String::new(),
            count: 2,
            analysis_profiles: Default::default(),
        }],
        ..Default::default()
    });
    assert_eq!(
        output::github::lines(&results),
        [
            "::error file=a%2Cb%3Ac.ts,line=7,title=r%3A1::100%25%0D%0Anext: ::x",
            "::warning file=d.ts,line=7,title=adv::soft",
            "::warning file=e.sql,line=7,title=adv::kept",
            "::error file=e.sql,line=3,title=unanalyzable::New unanalyzable: opaque",
            "::error file=e.sql,line=3,title=unanalyzable::New unanalyzable: new baseline site",
            "::error file=e.sql,line=7,title=unanalyzable::New unanalyzable: dup",
            "::error file=e.sql,line=7,title=unanalyzable::New unanalyzable: other",
            "::error file=f.sql,title=unproven-query::Stale baseline entry (2); prune with no-mistakes check --write-baseline",
        ]
    );
}

#[test]
fn github_annotations_cover_every_finding_family() {
    let violation = |detail: Option<&str>| no_mistakes::react_traits::Violation {
        component: "Button".into(),
        file: "a.tsx".into(),
        rule: "react-rule".into(),
        detail: detail.map(str::to_owned),
        fetch: None,
    };
    let mut results = check_runner::empty_results([None]);
    results.react = vec![violation(Some("why")), violation(None)];
    results.queues = vec![no_mistakes::queue::CheckFinding {
        kind: "orphan".into(),
        file: "q.ts".into(),
        line: 2,
        queue_file: None,
        queue_name: None,
        job: None,
        message: "queue".into(),
        severity: None,
    }];
    results.integration = vec![no_mistakes::integration_tests::IntegrationFinding {
        framework: "vitest".into(),
        suite: "s".into(),
        file: "i.ts".into(),
        line: 3,
        test_name: None,
        describe_path: Vec::new(),
        integration: None,
        message: "int".into(),
    }];
    results.codebase = vec![no_mistakes::codebase::unique_exports::UniqueExportFinding {
        rule: "unique".into(),
        file: "c.ts".into(),
        line: 4,
        export_name: "x".into(),
        export_kind: "const".into(),
        message: "dup".into(),
    }];
    assert_eq!(
        output::github::lines(&results),
        [
            "::error file=a.tsx,title=react-rule::Button: why",
            "::error file=a.tsx,title=react-rule::Button: react-rule",
            "::error file=q.ts,line=2,title=orphan::queue",
            "::error file=i.ts,line=3,title=integration%3Avitest::int",
            "::error file=c.ts,line=4,title=unique::dup",
        ]
    );
}

#[test]
fn github_annotations_cover_incomplete_checks_and_failing_warnings() {
    let mut results = check_runner::empty_results([None]);
    let mut failure =
        no_mistakes::codebase::check_outcome::CheckFailure::new("fact-extraction", "50%, broke");
    results.incomplete.push(failure.clone());
    failure.file = Some("src/a.ts".into());
    results.incomplete.push(failure);
    results.warnings = vec!["domain warning".into(), "analysis note".into()];
    results.analysis_warning_count = 1;
    assert_eq!(
        output::github::lines(&results),
        [
            "::error title=fact-extraction::50%25, broke",
            "::error file=src/a.ts,title=fact-extraction::50%25, broke",
            "::error title=warning::domain warning",
        ]
    );
}
