use no_mistakes_core::codebase::rules::RuleFinding;
use std::path::PathBuf;
fn marked(source: &str, marker: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| line.contains(marker).then_some(i + 1))
        .collect()
}
fn lines(rows: &[RuleFinding]) -> Vec<usize> {
    rows.iter().map(|row| row.line).collect()
}
#[test]
fn literal_scalar_reads_stay_decidable_and_tagged_assignment_results_cannot_escape() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-require-query-annotation/fixture/low-reference-uses",
    );
    let source = std::fs::read_to_string(root.join("src/query.ts")).unwrap();
    let missing = marked(&source, "EXPECT_MISSING_");
    let unknown = marked(&source, "EXPECT_UNKNOWN_");
    for policy in ["report", "advise", "ignore"] {
        let result = super::run_all_with_sql_verdicts(
            root.clone(),
            Some(root.join(format!(".no-mistakes-low-{policy}.yml"))),
            None,
            false,
            false,
            false,
        )
        .unwrap();
        let mut expected = missing.clone();
        if policy == "report" {
            expected.extend(&unknown);
            expected.sort_unstable();
        }
        assert_eq!(
            lines(&result.rules),
            expected,
            "{policy}: {:?}",
            result.rules
        );
        assert_eq!(
            lines(&result.advisories),
            if policy == "advise" {
                unknown.clone()
            } else {
                Vec::new()
            },
            "{policy}"
        );
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    }
}

#[test]
fn typed_executor_low_adopters_ignore_erased_uses_and_keep_statement_locations() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/low-typed-executors");
    let source = std::fs::read_to_string(root.join("src/query.ts")).unwrap();
    let non_sql = marked(&source, "// NON_SQL");
    let rules = [
        "postgres-no-offset",
        "postgres-require-query-annotation",
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
        "postgres-no-transformed-uuid-predicates",
    ];
    let annotation = "postgres-require-query-annotation";
    let locations = |rows: Vec<&RuleFinding>| {
        let mut sites = rows
            .into_iter()
            .map(|row| (row.file.clone(), row.line))
            .collect::<Vec<_>>();
        sites.sort_unstable();
        sites
    };
    for mode in ["default", "advise", "ignore"] {
        let result = super::run_all_with_sql_verdicts(
            root.clone(),
            Some(root.join(format!(".no-mistakes-{mode}.yml"))),
            None,
            false,
            false,
            false,
        )
        .unwrap();
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
        // Union syntax demand must not change the annotation receiver projection.
        let annotation_only = super::run_all_with_sql_verdicts(
            root.clone(),
            Some(root.join(format!(".no-mistakes-annotation-{mode}.yml"))),
            None,
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(
            locations(result.blocking_for_rule(annotation).collect()),
            locations(annotation_only.blocking_for_rule(annotation).collect()),
            "{mode}"
        );
        assert_eq!(
            locations(result.advisories_for_rule(annotation).collect()),
            locations(annotation_only.advisories_for_rule(annotation).collect()),
            "{mode}"
        );
        for rule in rules {
            let mut unknown = marked(&source, "// UNKNOWN");
            if matches!(
                rule,
                "postgres-no-offset"
                    | "postgres-require-query-annotation"
                    | "postgres-no-transformed-uuid-predicates"
            ) {
                unknown.extend(marked(&source, "// FALLBACK_UNKNOWN"));
            }
            // Annotation uses its own embedded projection: a visible head is
            // enough, and executor escapes are outside that rule's obligation.
            if rule != "postgres-require-query-annotation" {
                for marker in [
                    "// OUTSIDE",
                    "// ESCAPE",
                    "// RUNTIME_TYPE",
                    "// UNSUPPORTED_TYPE",
                ] {
                    unknown.extend(marked(&source, marker));
                }
            }
            unknown.sort_unstable();
            let violations = if rule == "postgres-no-offset" {
                marked(&source, "// OFFSET")
            } else {
                Vec::new()
            };
            let mut expected = violations;
            if mode == "default" {
                expected.extend(&unknown);
            }
            expected.sort_unstable();
            let mut actual = result
                .blocking_for_rule(rule)
                .map(|row| row.line)
                .collect::<Vec<_>>();
            actual.sort_unstable();
            assert_eq!(actual, expected, "{mode} {rule}: {:?}", result.rules);
            let mut advice = result
                .advisories_for_rule(rule)
                .map(|row| row.line)
                .collect::<Vec<_>>();
            advice.sort_unstable();
            assert_eq!(
                advice,
                if mode == "advise" {
                    unknown
                } else {
                    Vec::new()
                },
                "{mode} {rule}"
            );
            assert!(
                advice.iter().all(|line| !non_sql.contains(line)),
                "{mode} {rule}: non-SQL producer/read line advised: {advice:?}"
            );
        }
    }
}

#[path = "low_executor_transport_tests.rs"]
mod low_executor_transport_tests;

#[path = "low_executor_alias_tests.rs"]
mod low_executor_alias_tests;

#[path = "low_helper_recovery_tests.rs"]
mod low_helper_recovery_tests;

#[path = "low_helper_acceptance_tests.rs"]
mod low_helper_acceptance_tests;

#[path = "upper_patch_tests.rs"]
mod upper_patch_tests;

#[path = "offset_execution_ownership_tests.rs"]
mod offset_execution_ownership_tests;
