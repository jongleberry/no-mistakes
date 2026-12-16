use super::{extract, low, prepared::CachingFacts};
use no_mistakes_rule_kernel::config::analysis_policy::{
    EffectiveRuleAnalysis, Effort, Unanalyzable,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_ts_facts::ast::with_program;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/nextjs-no-caching")
}

#[test]
fn complete_empty_facts_skip_aggregate_scope_checks() {
    let root = fixture();
    for name in ["empty.ts", "disabled.ts"] {
        let path = root.join(name);
        let source = std::fs::read_to_string(&path).unwrap();
        let max = extract(&path, &source).unwrap();
        let low = with_program(&path, &source, |program, _| {
            low::extract_program(&path, &source, program)
        })
        .unwrap();
        for effort in [Effort::Max, Effort::Low] {
            for defer in [false, true] {
                let mut report = AnalysisDiagnostics::default();
                CachingFacts {
                    source: Some(&source),
                    parse_error: false,
                    low: Some(&low),
                    max: Some(&max),
                }
                .append(
                    &mut report,
                    &root,
                    &path,
                    || panic!("empty projection reached scope"),
                    EffectiveRuleAnalysis {
                        effort,
                        ..Default::default()
                    },
                    defer,
                )
                .unwrap();
                assert!(report.findings.is_empty() && report.advisories.is_empty());
            }
        }
    }
}

#[test]
fn empty_fact_fast_path_preserves_missing_source_and_projection_errors() {
    let root = fixture();
    let path = root.join("empty.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    for effort in [Effort::Max, Effort::Low] {
        for missing_source in [false, true] {
            for defer in [false, true] {
                let error = CachingFacts {
                    source: (!missing_source).then_some(source.as_str()),
                    parse_error: false,
                    low: (missing_source || effort == Effort::Max).then_some(&[]),
                    max: (missing_source || effort == Effort::Low).then_some(&[]),
                }
                .append(
                    &mut AnalysisDiagnostics::default(),
                    &root,
                    &path,
                    || true,
                    EffectiveRuleAnalysis {
                        effort,
                        ..Default::default()
                    },
                    defer,
                )
                .unwrap_err();
                let expected = if missing_source {
                    "requires source facts"
                } else {
                    "requires Next.js caching facts"
                };
                assert!(error.to_string().contains(expected), "{error}");
            }
        }
    }
}

#[test]
fn nonempty_low_unanalyzable_facts_keep_scope_checks_even_when_ignored() {
    let root = fixture();
    let path = root.join("uncertain.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let low = with_program(&path, &source, |program, _| {
        low::extract_program(&path, &source, program)
    })
    .unwrap();
    for unanalyzable in [Unanalyzable::Ignore, Unanalyzable::Advise] {
        for defer in [false, true] {
            let mut checked = false;
            let mut report = AnalysisDiagnostics::default();
            CachingFacts {
                source: Some(&source),
                parse_error: false,
                low: Some(&low),
                max: Some(&[]),
            }
            .append(
                &mut report,
                &root,
                &path,
                || {
                    checked = true;
                    true
                },
                EffectiveRuleAnalysis {
                    effort: Effort::Low,
                    unanalyzable,
                },
                defer,
            )
            .unwrap();
            assert!(checked);
            assert!(report.findings.is_empty());
            assert_eq!(
                report.advisories.len(),
                usize::from(unanalyzable == Unanalyzable::Advise)
            );
        }
    }
}
