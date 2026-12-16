use super::{Returns, Saved};
use crate::extract::extract_held_client_tests::extract_held_client;

#[test]
fn leaving_a_block_restores_the_outer_producer() {
    let mut bindings = Returns::default();
    let mut outer = Saved::default();
    outer.direct.insert((1, 3));
    bindings.current.insert("pending", outer);
    bindings.enter();
    bindings.shadow("pending");
    assert!(bindings.lookup("pending").unwrap().direct.is_empty());
    bindings.leave();
    assert!(bindings.lookup("pending").unwrap().direct.contains(&(1, 3)));
}

fn joined_lines(source: &str) -> Vec<usize> {
    let mut lines: Vec<_> = extract_held_client(source)
        .callback_joins
        .into_iter()
        .map(|(start, _)| source[..start as usize].lines().count())
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn returned_identifier_selects_its_own_producer_and_follows_aliases() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/returned-identifier/src/example.ts");
    assert_eq!(joined_lines(source), [19, 38]);
}

#[test]
fn returned_combinators_consume_only_their_inputs() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/returned-combinators/src/example.ts");
    assert_eq!(
        joined_lines(source),
        [12, 19, 26, 33, 54, 61, 68, 91, 101, 111, 125, 141, 150]
    );
}

#[test]
fn return_adoption_follows_cleanup_for_direct_checkouts() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/returned-combinators/src/example.ts");
    let facts = extract_held_client(source);
    let mut lines: Vec<_> = facts
        .awaited_calls
        .into_iter()
        .filter(|&(start, end)| &source[start as usize..end as usize] == "schedule()")
        .map(|(start, _)| source[..start as usize].lines().count())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [101, 141]);
}
