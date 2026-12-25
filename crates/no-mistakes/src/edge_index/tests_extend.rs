use super::*;

fn edge(from: &str, to: &str, kind: u8) -> CanonicalEdge<String, u8> {
    CanonicalEdge::new(from.to_owned(), to.to_owned(), kind)
}

#[test]
fn extend_edges_preserving_ordinals_matches_rebuild_cases() {
    for (label, base, incoming, expected_edges, expected_a_ordinals) in [
        (
            "empty incoming leaves base ordinals",
            vec![edge("a", "b", 1)],
            vec![],
            vec![edge("a", "b", 1)],
            Some(&[0][..]),
        ),
        (
            "new source appends after base",
            vec![edge("a", "b", 1)],
            vec![edge("c", "d", 2)],
            vec![edge("a", "b", 1), edge("c", "d", 2)],
            Some(&[0][..]),
        ),
        (
            "existing source new target keeps first-seen",
            vec![edge("a", "b", 1)],
            vec![edge("a", "c", 2)],
            vec![edge("a", "b", 1), edge("a", "c", 2)],
            Some(&[0, 1][..]),
        ),
        (
            "duplicate of existing is skipped",
            vec![edge("a", "b", 1)],
            vec![edge("a", "b", 1), edge("a", "c", 2)],
            vec![edge("a", "b", 1), edge("a", "c", 2)],
            Some(&[0, 1][..]),
        ),
        (
            "duplicate within incoming batch is skipped",
            vec![edge("a", "b", 1)],
            vec![edge("c", "d", 2), edge("c", "d", 2)],
            vec![edge("a", "b", 1), edge("c", "d", 2)],
            Some(&[0][..]),
        ),
        (
            "same endpoints different kind is accepted",
            vec![edge("a", "b", 1)],
            vec![edge("a", "b", 2)],
            vec![edge("a", "b", 1), edge("a", "b", 2)],
            Some(&[0, 1][..]),
        ),
        (
            "new source after isolated node",
            vec![],
            vec![edge("a", "b", 1)],
            vec![edge("a", "b", 1)],
            Some(&[0][..]),
        ),
    ] {
        let rebuilt = EdgeIndex::from_edges_and_nodes(
            base.iter().cloned().chain(incoming.iter().cloned()),
            std::iter::empty(),
        );
        let mut appended = EdgeIndex::from_edges_and_nodes(base, std::iter::empty());
        appended.extend_edges_preserving_ordinals(incoming);
        assert_eq!(appended.edges_vec(), expected_edges, "{label}");
        assert_eq!(appended.edges_vec(), rebuilt.edges_vec(), "{label}");
        assert_eq!(
            appended.forward_ordinals_of(&"a".to_owned()),
            expected_a_ordinals,
            "{label}"
        );
        assert_eq!(
            appended.traverse(&["a".into()], EdgeDirection::Dependencies, Some(1)),
            rebuilt.traverse(&["a".into()], EdgeDirection::Dependencies, Some(1)),
            "{label}",
        );
    }
}

#[test]
fn extend_edges_from_seeded_empty_source_hits_existing_adjacency() {
    let mut index =
        EdgeIndex::from_edges_and_nodes(std::iter::empty(), ["a".to_owned(), "orphan".to_owned()]);
    index.extend_edges_preserving_ordinals([
        edge("a", "b", 1),
        edge("a", "b", 1),
        edge("a", "b", 2),
        edge("a", "c", 3),
        edge("z", "b", 4),
        edge("z", "b", 4),
    ]);
    assert_eq!(
        index.edges_vec(),
        &[
            edge("a", "b", 1),
            edge("a", "b", 2),
            edge("a", "c", 3),
            edge("z", "b", 4)
        ]
    );
    assert_eq!(
        index.forward_ordinals_of(&"a".to_owned()),
        Some(&[0, 1, 2][..])
    );
    assert!(index
        .forward_neighbors(&"orphan".to_owned())
        .is_some_and(|n| n.is_empty()));
    assert_eq!(
        index.reverse_ordinals_of(&"b".to_owned()),
        Some(&[0, 1, 3][..])
    );
}

#[test]
fn extend_edges_records_reverse_ordinals_for_new_targets() {
    let mut index = EdgeIndex::from_edges([edge("a", "b", 1)]);
    index.extend_edges_preserving_ordinals([edge("c", "b", 2), edge("c", "d", 3)]);
    assert_eq!(
        index.reverse_ordinals_of(&"b".to_owned()),
        Some(&[0, 1][..])
    );
    assert_eq!(index.reverse_ordinals_of(&"d".to_owned()), Some(&[2][..]));
}

#[test]
fn setup_edge_overlay_keeps_base_ordinals_and_only_sorts_affected_lists() {
    let base = EdgeIndex::from_edges_and_nodes(
        [edge("a", "z", 1), edge("b", "c", 1), edge("b", "d", 1)],
        ["isolated".to_owned()],
    );
    let mut keyed = Vec::new();
    let overlay = SetupEdgeOverlay::from_setup_edges(
        &base,
        [edge("a", "m", 2), edge("a", "m", 2), edge("a", "z", 1)].into(),
        |pair| {
            keyed.push(pair.0.clone());
            pair.clone()
        },
    );
    assert!(!keyed.iter().any(|name| name == "c" || name == "d"));
    let view = TraversalEdges::new(&base, Some(&overlay));
    assert_eq!(base.edges_len(), 3);
    assert!(view
        .forward_neighbors(&"isolated".to_owned())
        .unwrap()
        .is_empty());
    assert!(view.forward_neighbors(&"m".to_owned()).unwrap().is_empty());
    assert!(view.forward_neighbors(&"z".to_owned()).unwrap().is_empty());
    assert_eq!(
        view.forward_neighbors(&"a".to_owned()).unwrap(),
        vec![("m".to_owned(), 2), ("z".to_owned(), 1)]
    );
    assert_eq!(
        view.reverse_neighbors(&"m".to_owned()).unwrap(),
        vec![("a".to_owned(), 2)]
    );
}
