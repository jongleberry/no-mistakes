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
    // The saved producers are on 19 and 38. The other lines hold returned calls.
    assert_eq!(joined_lines(source), [7, 7, 7, 11, 18, 19, 25, 36, 38, 40]);
}

#[test]
fn returned_combinators_consume_only_their_inputs() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/returned-combinators/src/example.ts");
    assert_eq!(
        joined_lines(source),
        [
            7, 7, 7, 11, 12, 13, 18, 19, 20, 25, 26, 27, 32, 33, 34, 39, 41, 46, 48, 53, 54, 55,
            60, 61, 62, 67, 68, 70, 70, 75, 82, 84, 91, 92, 101, 102, 110, 111, 112, 112, 117, 119,
            119, 124, 125, 127, 127, 132, 134, 134, 141, 142, 149, 150, 151, 151
        ]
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

#[test]
fn logical_and_skips_left_operand_while_or_and_coalesce_keep_both() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/returned-logical/src/example.ts");
    // Lines 7, 13, 19, 25, 31, 38 are the outer `withTransaction(...)` returns.
    // Lines 8 (`fetch(url) && 1`) and 32 (`pending && 1`) are not joined.
    assert_eq!(
        joined_lines(source),
        [7, 13, 14, 19, 20, 25, 26, 31, 38, 39]
    );
}
