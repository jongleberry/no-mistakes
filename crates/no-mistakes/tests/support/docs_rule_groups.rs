use super::rule_docs_helpers::{read, repo_root};
use no_mistakes::codebase::rules::rule_groups::{rules_in_group, RuleGroup};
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
    let mut in_union = false;
    let mut out = Vec::new();
    for line in dts.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("export type CheckRuleGroup =") {
            in_union = true;
            continue;
        }
        if !in_union {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("| \"") {
            if let Some((name, tail)) = rest.split_once('"') {
                out.push(name.to_owned());
                if tail.ends_with(';') {
                    break;
                }
            }
        } else if trimmed.is_empty() {
            break;
        }
    }
    out
}
