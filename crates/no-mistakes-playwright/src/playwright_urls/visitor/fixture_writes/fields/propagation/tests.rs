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

#[test]
fn different_tails_share_property_text_and_keep_wildcards_distinct() {
    let [child, parent, alias] = [0, 1, 2].map(super::SymbolId::new);
    let mut fields = super::Fields::default();
    fields
        .writes
        .insert(child, vec![vec![Some("page".into())], vec![None]]);
    fields
        .paths
        .insert(child, vec![(vec![Some("context".into())], parent)]);
    let aliases = super::HashMap::from([(parent, vec![alias])]);
    let selections = fields.propagate(&aliases, &mut super::HashSet::new());

    assert_eq!(selections.names.len(), 2);
    assert_eq!(selections.nodes.len(), 4);
    assert_eq!(selections.writes[&parent].len(), 2);
    assert!(selections.matches(alias, &[Some("context".into()), Some("other".into())]));
    assert!(!selections.matches(alias, &[Some("other".into()), Some("page".into())]));
}
