use super::ignores_all;
use serde_yaml::Value;

fn entries(source: &str) -> Vec<super::IgnoreEntry> {
    let value: Value = serde_yaml::from_str(source).unwrap();
    ignores_all([(0, &value)], source)
}

#[test]
fn flow_list_reports_each_entry_on_its_line() {
    let source = "id: widgets\nignores: ['src/missing.ts', 'src/items.ts']\n";
    let entries = entries(source);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].pattern, "src/missing.ts");
    assert_eq!(entries[0].line, 2);
    assert_eq!(entries[1].pattern, "src/items.ts");
    assert_eq!(entries[1].line, 2);
}

#[test]
fn block_list_uses_each_entry_line() {
    let source = "ignores:\n  - src/missing.ts\n  - src/items.ts\n";
    let entries = entries(source);
    assert_eq!(entries[0].line, 2);
    assert_eq!(entries[1].line, 3);
}

#[test]
fn repeated_pattern_uses_the_next_line() {
    let source = "ignores:\n  - src/items.ts\n  - src/items.ts\n";
    let entries = entries(source);
    assert_eq!(entries[0].line, 2);
    assert_eq!(entries[1].line, 3);
}

#[test]
fn empty_glob_skips_glob_lines_already_used_by_patterns() {
    let source = "ignores:\n  - glob: src/items.ts\n  - glob: \"\"\n";
    let entries = entries(source);
    assert_eq!(entries[0].line, 2);
    assert!(!entries[0].invalid_shape);
    assert_eq!(entries[1].line, 3);
    assert!(entries[1].invalid_shape);
}

#[test]
fn later_documents_keep_their_own_lines() {
    let source = "\
id: first
ignores:
  - src/missing.ts
---
id: second
ignores:
  - src/items.ts
";
    let documents = no_mistakes_core::codebase::structured_value::parse_yaml_documents(source);
    assert!(documents.errors.is_empty());
    let entries = ignores_all(documents.indexed_values(), source);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].pattern, "src/missing.ts");
    assert_eq!(entries[0].line, 3);
    assert_eq!(entries[1].pattern, "src/items.ts");
    assert_eq!(entries[1].line, 7);
}

#[test]
fn pattern_key_does_not_shift_the_ignore_line() {
    let source = "\
id: widgets
rule:
  pattern: src/missing.ts
ignores:
  - src/missing.ts
";
    let entries = entries(source);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].line, 5);
}

#[test]
fn block_ends_at_the_next_key_and_a_scalar_ignores_line_is_not_an_entry() {
    let source = "\
id: widgets
ignores:
  - src/orders.ts
done: true
---
id: also
ignores: src/also.ts
---
id: orders
ignores:
  - src/missing.ts
";
    let documents = no_mistakes_core::codebase::structured_value::parse_yaml_documents(source);
    assert!(documents.errors.is_empty());
    let entries = ignores_all(documents.indexed_values(), source);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].pattern, "src/orders.ts");
    assert_eq!(entries[0].line, 3);
    assert!(entries[1].invalid_shape);
    assert_eq!(entries[2].pattern, "src/missing.ts");
    assert_eq!(entries[2].line, 11);
}

#[test]
fn comment_after_ignores_keeps_the_entry_line() {
    let source = "\
id: widgets
language: TypeScript
rule:
  pattern: listWidgets()
ignores: # generated
  - src/missing.ts
";
    let entries = entries(source);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].line, 6);
}

#[test]
fn flow_list_reports_each_continued_line() {
    let source = "\
id: widgets
ignores: [
  src/missing.ts,
  src/also-missing.ts,
]
";
    let entries = entries(source);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].line, 3);
    assert_eq!(entries[1].line, 4);
}

#[test]
fn same_indent_sequence_is_an_entry() {
    let source = "\
id: widgets
ignores:
- src/missing.ts
";
    let entries = entries(source);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].line, 3);
}

#[test]
fn aliased_ignore_mapping_keeps_occurrence_line() {
    let source = "\
defaults:
  shared: &shared
    glob: src/missing.ts
    caseInsensitive: true
  empty: &empty
    glob: \"\"
ignores:
  - *shared
  - *empty
  - glob: src/direct.ts
";
    let entries = entries(source);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].pattern, "src/missing.ts");
    assert_eq!(entries[0].line, 8);
    assert!(entries[0].case_insensitive);
    assert!(!entries[0].invalid_shape);
    assert_eq!(entries[1].line, 9);
    assert!(entries[1].invalid_shape);
    assert_eq!(entries[2].pattern, "src/direct.ts");
    assert_eq!(entries[2].line, 10);
}

#[test]
fn inherited_glob_keeps_its_definition_line() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/yaml/inherited-ignore-glob.yml"
    ));
    let documents = no_mistakes_core::codebase::structured_value::parse_yaml_documents(source);
    assert!(documents.errors.is_empty());
    let entries = ignores_all(documents.indexed_values(), source);
    assert_eq!(
        entries.iter().map(|entry| entry.line).collect::<Vec<_>>(),
        [3, 5, 11]
    );
    assert_eq!(entries[0].pattern, "src/missing.ts");
    assert!(entries[1].invalid_shape);
    assert_eq!(entries[2].pattern, "src/own.ts");
}

#[test]
fn rule_ids_read_sequence_mapping_and_ignore_other_documents() {
    let source = "- id: first\n- name: no-id\n- id: second\n---\nid: third\n---\njust a scalar\n";
    let documents = no_mistakes_core::codebase::structured_value::parse_yaml_documents(source);
    assert!(documents.errors.is_empty());
    assert_eq!(
        super::rule_ids(documents.indexed_values()),
        ["first", "second", "third"]
    );
}
