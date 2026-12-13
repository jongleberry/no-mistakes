use super::rule_docs_helpers::{read, repo_root};
use no_mistakes::codebase::rules::rule_groups::{rules_in_group, RuleGroup};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Declaration, Statement, TSLiteral, TSType};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::BTreeMap;

#[test]
fn rule_groups_in_docs_and_declarations_match_code() {
    let root = repo_root();
    let expected: BTreeMap<String, Vec<String>> = RuleGroup::ALL
        .iter()
        .map(|group| {
            (
                group.as_str().to_owned(),
                rules_in_group(*group)
                    .iter()
                    .map(|id| (*id).to_owned())
                    .collect(),
            )
        })
        .collect();

    let readme = read(&root.join("docs/rules/README.md"));
    let documented = parse_rule_groups_table(&readme);
    assert_eq!(
        documented, expected,
        "docs/rules/README.md `## Rule Groups` must match RuleGroup::ALL and rules_in_group()"
    );

    let dts = read(&root.join("packages/no-mistakes/traversal-types.d.ts"));
    let dts_groups = parse_dts_check_rule_group(&dts);
    let expected_groups: Vec<String> = expected.keys().cloned().collect();
    assert_eq!(
        dts_groups, expected_groups,
        "packages/no-mistakes/traversal-types.d.ts CheckRuleGroup must match RuleGroup::ALL"
    );
}

fn parse_rule_groups_table(readme: &str) -> BTreeMap<String, Vec<String>> {
    let mut in_section = false;
    let mut out = BTreeMap::new();
    for line in readme.lines() {
        if line.trim() == "## Rule Groups" {
            in_section = true;
            continue;
        }
        if in_section && line.starts_with("## ") {
            break;
        }
        if !in_section || !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .collect();
        if cells.len() != 2 || cells[0] == "Group" || cells[0].chars().all(|c| c == '-') {
            continue;
        }
        let group = cells[0].trim_matches('`').to_owned();
        let rules: Vec<String> = cells[1]
            .split(',')
            .map(|item| item.trim().trim_matches('`').to_owned())
            .filter(|item| !item.is_empty())
            .collect();
        assert!(
            out.insert(group.clone(), rules).is_none(),
            "duplicate group `{group}` in docs/rules/README.md"
        );
    }
    out
}

fn parse_dts_check_rule_group(dts: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, dts, SourceType::d_ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let union = parsed.program.body.iter().find_map(|statement| {
        let Statement::ExportDeclaration(export) = statement else {
            return None;
        };
        let Declaration::TSTypeAliasDeclaration(alias) = &export.declaration else {
            return None;
        };
        (alias.id.name == "CheckRuleGroup").then_some(&alias.type_annotation)
    });
    let Some(TSType::TSUnionType(union)) = union else {
        panic!("CheckRuleGroup must export a union of string literals");
    };
    union
        .types
        .iter()
        .map(|member| {
            let TSType::TSLiteralType(literal) = member else {
                panic!("CheckRuleGroup union member must be a string literal: {member:?}");
            };
            let TSLiteral::StringLiteral(value) = &literal.literal else {
                panic!("CheckRuleGroup union member must be a string literal: {member:?}");
            };
            value
                .value
                .as_str()
                .expect("group name must be UTF-8")
                .to_owned()
        })
        .collect()
}

#[test]
#[should_panic(expected = "CheckRuleGroup union member must be a string literal")]
fn rule_groups_reject_a_widened_declaration() {
    parse_dts_check_rule_group(r#"export type CheckRuleGroup = "rust" | string;"#);
}

#[test]
fn playwright_test_flow_is_linked_from_both_lints_and_check_entrypoints() {
    let root = repo_root();
    let rule = no_mistakes::playwright::rules::PLAYWRIGHT_TEST_FLOW;
    assert!(rules_in_group(RuleGroup::Playwright).contains(&rule));
    for doc in [
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-assert-after-navigation.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-require-interaction.md",
    ] {
        assert!(
            read(&root.join(doc)).contains("rules/playwright-test-flow.md"),
            "{doc}"
        );
    }
}
