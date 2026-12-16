use super::{evaluate, Proof};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct Import<'a> {
    line: usize,
    module: &'a str,
    #[serde(borrow)]
    guards: Vec<&'a str>,
    uncertainty: Option<&'a str>,
    target: Option<&'a str>,
    #[serde(default)]
    skipped: bool,
}

#[test]
fn evaluates_imports_using_supplied_guard_and_scope_facts() {
    let facts: Vec<Import<'_>> =
        serde_json::from_str(include_str!("fixtures/imports.json")).unwrap();
    let modules = HashSet::from(["Darwin".to_owned()]);
    for fact in facts {
        let guards: Vec<_> = fact
            .guards
            .into_iter()
            .map(|guard| match guard {
                "*" => Proof::All,
                module => Proof::Modules(vec![module]),
            })
            .collect();
        let finding = evaluate(
            "PortableTests.swift",
            fact.line,
            fact.module,
            &guards,
            &modules,
            fact.uncertainty,
            Some("Keep tests portable"),
        );
        if fact.skipped {
            assert!(finding.is_none());
        } else {
            let finding = finding.unwrap();
            assert_eq!(finding.line, fact.line);
            assert_eq!(finding.target.as_deref(), fact.target);
            assert!(finding.message.ends_with("Keep tests portable"));
        }
    }
}
