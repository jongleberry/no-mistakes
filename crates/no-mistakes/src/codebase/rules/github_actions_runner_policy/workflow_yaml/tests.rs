use super::*;

#[test]
fn alias_copy_budget_accounts_for_scalar_bytes_before_materializing() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/copy-budget.yml")).unwrap();
    let doc = Document::parse_single_with_scalars(&source).ok().unwrap();
    let root = doc.roots()[0];
    let budget = std::mem::size_of::<Value>() + 32;
    let short = doc.field(root, "short").unwrap();
    let long = doc.field(root, "long").unwrap();
    let mut remaining = budget;
    assert_eq!(value(&doc, short, 0, &mut remaining), Some(Value::String("tiny".into())));
    assert_eq!(remaining, 28);
    let mut remaining = budget;
    assert!(value(&doc, long, 0, &mut remaining).is_none());
    assert_eq!(remaining, budget);
}
