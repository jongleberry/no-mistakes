use super::RuleExecutionScope;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef, RuleScope};

fn rule(rule: &str, targeted: bool) -> RuleDef {
    RuleDef {
        rule: rule.to_string(),
        scope: targeted.then_some(RuleScope::Repository),
        ..RuleDef::default()
    }
}

fn rows(entries: Vec<(usize, &RuleDef)>) -> Vec<usize> {
    entries.into_iter().map(|(row, _)| row).collect()
}

#[test]
fn execution_scope_keeps_configuration_visible_and_selects_one_ordinal() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(rule("selected", true));
    config.rules.push(rule("other", true));
    config.rules.push(rule("selected", true));

    let scoped = config.scoped_for_rule_execution("selected", Some(vec![2]));

    assert_eq!(scoped.rules.len(), 3);
    assert!(scoped.rules.iter().all(|rule| rule.enabled));
    assert!(scoped.rule_execution_selects("selected"));
    assert!(!scoped.rule_execution_selects("other"));
    assert_eq!(rows(scoped.rule_application_entries("selected")), vec![2]);
    assert_eq!(rows(scoped.rule_application_entries("other")), vec![1]);
    assert_eq!(scoped.rules[0].resolved_application_index, None);
    assert_eq!(scoped.rules[2].resolved_application_index, Some(2));

    let scope: &RuleExecutionScope = scoped
        .rule_execution_scope
        .as_ref()
        .expect("selected rule scope");
    assert_eq!(scope.rule_id, "selected");
    assert_eq!(scope.application_ordinals, Some(vec![2]));
}
