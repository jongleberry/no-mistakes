use super::walk::{action, element, Action};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Grammar<'a> = BTreeMap<&'a str, &'a Value>;

fn expand<'a>(grammar: &Grammar<'a>, kind: &'a str, leaves: &mut BTreeSet<&'a str>) {
    if let Some(children) = grammar[kind]["subtypes"].as_array() {
        for child in children {
            if child["named"] != true {
                continue;
            }
            expand(grammar, child["type"].as_str().unwrap(), leaves);
        }
    } else {
        leaves.insert(kind);
    }
}

#[test]
fn grammar_children_dispatch_as_statements_expressions_or_metadata() {
    let nodes: Vec<Value> = serde_json::from_str(tree_sitter_c_sharp::NODE_TYPES).unwrap();
    let grammar: Grammar<'_> = nodes
        .iter()
        .filter(|n| n["named"] == true)
        .map(|n| (n["type"].as_str().unwrap(), n))
        .collect();
    let kinds = |kind| {
        let mut set = BTreeSet::new();
        expand(&grammar, kind, &mut set);
        set
    };
    let statements = kinds("statement");
    let expressions = kinds("expression");
    let mut children = kinds("type");
    children.extend(kinds("declaration"));
    children.extend(&expressions);
    children.extend(&statements);
    for parent in [
        "local_declaration_statement",
        "foreach_statement",
        "for_statement",
        "using_statement",
        "fixed_statement",
        "declaration_list",
        "class_declaration",
    ] {
        let node = grammar[parent];
        for field in node["fields"]
            .as_object()
            .unwrap()
            .values()
            .chain([&node["children"]])
        {
            for child in field["types"].as_array().into_iter().flatten() {
                if child["named"] == true {
                    expand(&grammar, child["type"].as_str().unwrap(), &mut children);
                }
            }
        }
    }
    for kind in children {
        let transfer = element(kind);
        if statements.contains(kind) {
            assert!(action(kind).is_some(), "{kind}");
        } else if expressions.contains(kind) {
            assert!(matches!(transfer, Action::Eval), "{kind}");
        } else if kind == "variable_declaration" {
            assert!(matches!(transfer, Action::Declare));
        } else {
            assert!(matches!(transfer, Action::Skip), "{kind}");
        }
    }
}

#[test]
fn metadata_and_terminators_do_not_hide_independent_readers() {
    let calls = super::extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Entries.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 26);
    for pair in calls.as_chunks::<2>().0 {
        assert_eq!(
            pair[0].sql_text.as_deref(),
            Some("SELECT 1 OFFSET 1"),
            "line {}",
            pair[0].line
        );
        assert_eq!(pair[1].sql_text.as_deref(), Some("SELECT 1"));
    }
}

#[test]
fn member_bodies_and_initializers_preserve_literal_pairs() {
    let calls = super::extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Members.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 40);
    let (calls, dead) = calls.split_at(38);
    assert!(dead.iter().all(|call| call.sql_text.is_none()));
    for [bad, clean] in calls.as_chunks::<2>().0 {
        assert_eq!(
            bad.sql_text.as_deref(),
            Some("SELECT 1 OFFSET 1"),
            "line {}",
            bad.line
        );
        assert_eq!(
            clean.sql_text.as_deref(),
            Some("SELECT 1"),
            "line {}",
            clean.line
        );
    }
}
