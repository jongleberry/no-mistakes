use super::{DeferredExpansions, Flow, WriteSets};

#[test]
fn truncation_allows_discarded_deferred_advisories_to_be_replayed() {
    let mut flow = Flow::default();
    let write_sets = WriteSets::new(&[]);
    let first = (1, "first advisory".to_owned());
    let second = (2, "second advisory".to_owned());
    for (index, warning) in [(1, &first), (2, &second)] {
        flow.deferred_expansions.insert(
            index,
            DeferredExpansions {
                unanalyzable: vec![warning.clone()],
                ..DeferredExpansions::default()
            },
        );
        flow.emit_deferred_expansions(index, true, &write_sets, &Default::default());
    }
    flow.truncate_unanalyzable(1);
    flow.emit_deferred_expansions(1, true, &write_sets, &Default::default());
    flow.emit_deferred_expansions(2, true, &write_sets, &Default::default());
    assert_eq!(flow.unanalyzable, [first, second]);
}
