use super::Selections;

#[test]
fn equivalent_aliases_share_the_same_selection_and_suffix() {
    let mut selections = Selections::default();
    let suffix = selections.prepend(&[None, Some("page".into())], None);
    let nested = selections.prepend(&[Some("context".into())], suffix);
    let direct = selections.prepend(&[Some("context".into()), None, Some("page".into())], None);

    assert_eq!(direct, nested);
    assert_eq!(selections.nodes.len(), 3);
    assert_eq!(selections.len(direct), 3);
}
