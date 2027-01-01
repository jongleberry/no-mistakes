use super::*;
use crate::CheckFactMapPostgresExt as _;

#[test]
fn a_rule_exemption_requires_every_gap_producer_to_exempt_the_call() {
    let path = Path::new("src/queries.ts");
    let options = EmbeddedSqlOptions::default();
    for reasons in [
        vec![Some("composition".into())],
        vec![Some("composition".into()), None],
        vec![None, Some("composition".into())],
    ] {
        let mut facts = CheckFactMap::default();
        facts.enable_baseline_sql_gaps();
        let expected = (reasons.len() == 1).then_some("composition");
        for reason in reasons {
            facts.record_baseline_sql_gap_with_exemption(
                path,
                (0, 1),
                1,
                (&options, false),
                ["SELECT"],
                reason,
            );
        }
        let recorded = facts
            .baseline_sql_gaps
            .as_ref()
            .unwrap()
            .gaps
            .get(path)
            .unwrap();
        let mut site = recorded[&(0, 1)].clone();
        assert_eq!(site.take_rule_exemption().as_deref(), expected);
    }
}

#[test]
fn shared_exemptions_choose_the_same_reason_in_both_recording_orders() {
    let path = Path::new("src/queries.ts");
    let options = EmbeddedSqlOptions::default();
    for reasons in [["z-rule", "a-rule"], ["a-rule", "z-rule"]] {
        let mut facts = CheckFactMap::default();
        facts.enable_baseline_sql_gaps();
        for reason in reasons {
            facts.record_baseline_sql_gap_with_exemption(
                path,
                (0, 1),
                1,
                (&options, false),
                ["SELECT"],
                Some(reason.into()),
            );
        }
        let recorded = facts
            .baseline_sql_gaps
            .as_ref()
            .unwrap()
            .gaps
            .get(path)
            .unwrap();
        let mut site = recorded[&(0, 1)].clone();
        assert_eq!(site.take_rule_exemption().as_deref(), Some("a-rule"));
    }
}
