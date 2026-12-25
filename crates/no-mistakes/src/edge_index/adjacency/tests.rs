use super::super::{CanonicalEdge, EdgeIndex, SetupEdgeOverlay, TraversalEdges};
use super::EdgeNeighbors;

#[test]
fn edge_neighbors_eq_slice_and_vec_and_double_ended_iter() {
    let owned = vec![("b".to_owned(), 1_u8), ("c".to_owned(), 2)];
    let wrong = vec![("b".to_owned(), 1_u8)];
    let view = EdgeNeighbors::from_slice(&owned);

    assert_eq!(view.len(), 2);
    assert!(!view.is_empty());
    assert_eq!(view, owned.as_slice());
    assert_eq!(view, owned);
    assert_ne!(view, wrong.as_slice());
    assert_ne!(view, wrong);
    assert_eq!(
        view.iter()
            .rev()
            .map(|(n, k)| (n.as_str(), *k))
            .collect::<Vec<_>>(),
        vec![("c", 2), ("b", 1)]
    );
}

#[test]
fn setup_edge_overlay_matches_base_plus_setup_without_touching_other_nodes() {
    let base = EdgeIndex::from_edges_and_nodes(
        [
            CanonicalEdge::new("a".to_owned(), "z".to_owned(), 1_u8),
            CanonicalEdge::new("b".to_owned(), "c".to_owned(), 1_u8),
        ],
        ["isolated".to_owned()],
    );
    let empty_overlay = SetupEdgeOverlay::from_setup_edges(&base, Vec::new(), |pair| pair.clone());
    let empty_view = TraversalEdges::new(&base, Some(&empty_overlay));
    assert!(empty_view.contains_forward(&"isolated".to_owned()));
    assert_eq!(
        empty_view.forward_neighbors(&"a".to_owned()),
        base.forward_neighbors(&"a".to_owned())
    );

    let mut keyed = Vec::new();
    let overlay = SetupEdgeOverlay::from_setup_edges(
        &base,
        vec![
            CanonicalEdge::new("a".to_owned(), "m".to_owned(), 2_u8),
            CanonicalEdge::new("a".to_owned(), "m".to_owned(), 2_u8),
            CanonicalEdge::new("a".to_owned(), "z".to_owned(), 1_u8),
        ],
        |pair| {
            keyed.push(pair.0.clone());
            pair.clone()
        },
    );
    assert!(!keyed.iter().any(|name| name == "c" || name == "b"));
    let view = TraversalEdges::new(&base, Some(&overlay));
    assert!(view.contains_forward(&"isolated".to_owned()));
    assert!(view.contains_forward(&"m".to_owned()));
    assert!(view.forward_neighbors(&"m".to_owned()).unwrap().is_empty());
    assert_eq!(
        view.forward_neighbors(&"a".to_owned()).unwrap(),
        vec![("m".to_owned(), 2_u8), ("z".to_owned(), 1_u8)]
    );
    assert_eq!(
        view.reverse_neighbors(&"m".to_owned()).unwrap(),
        vec![("a".to_owned(), 2_u8)]
    );
}
