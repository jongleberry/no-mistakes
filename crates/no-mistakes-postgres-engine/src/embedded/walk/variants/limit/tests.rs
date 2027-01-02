use super::{binary_alternatives, bounded, Recovered};
use crate::test_support::allocations::observe;

fn value(line: u32) -> Recovered {
    let mut value = Recovered::empty(line);
    value.sql = "/* lookup */ SELECT id FROM widgets".into();
    value.origins = vec![line; value.sql.len()];
    value
}

#[test]
fn variant_comparison_does_not_allocate() {
    let left = value(1);
    let mut right = left.clone();
    right.first_append_offset = Some(2);
    let (matches, allocations) = observe(|| left.same_value(&right));
    assert!(matches);
    assert_eq!(allocations, 0);

    right.origins[0] += 1;
    assert!(!left.same_value(&right));
}

#[test]
fn distinct_variants_move_into_the_result() {
    let input = (1..=16).map(value).collect();
    let (variants, allocations) = observe(|| bounded(input));
    let variants = variants.unwrap();
    assert!(variants.iter().map(|value| value.line).eq(1..=16));
    assert!(allocations <= 4, "{allocations} allocations");
}

#[test]
fn duplicate_variants_merge_append_metadata() {
    let mut first = value(1);
    first.choices = vec![(9, 1), (3, 0)];
    first.first_append_offset = Some(2);
    first.append_sites = vec![31];
    first.decision_offs = vec![(9, 10, 0)];

    let mut duplicate = first.clone();
    duplicate.choices = vec![(3, 0), (9, 1), (3, 0)];
    duplicate.first_append_offset = Some(4);
    duplicate.append_sites = vec![32];
    duplicate.decision_offs = vec![(3, 12, 1)];
    duplicate.type_annotation = true;

    let variants = bounded(vec![first, duplicate]).unwrap();
    let [merged] = variants.as_slice() else {
        panic!("expected one deduplicated variant, got {}", variants.len());
    };
    assert_eq!(merged.choices, [(3, 0), (9, 1)]);
    assert_eq!(merged.first_append_offset, Some(4));
    assert_eq!(merged.append_sites, [31, 32]);
    assert_eq!(merged.append_decisions, [3, 9]);
    assert!(merged.type_annotation);
}

#[test]
fn binary_join_ignores_only_the_joined_choice_and_enumeration_marker() {
    let mut left = value(1);
    left.choices = vec![(2, 0), (1, 0)];
    let mut right = left.clone();
    right.choices = vec![(2, 1), (1, 0), (1, 0)];
    right.enumerated = true;
    let mut distinct = right.clone();
    distinct.origins[0] += 1;
    let left = vec![left];
    let right = vec![distinct.clone(), right];
    let (variants, allocations) = observe(|| binary_alternatives(left, right, 2));
    let variants = variants.unwrap();
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].choices, [(1, 0)]);
    assert!(variants[0].enumerated);
    assert_eq!(variants[1].choices, [(1, 0), (2, 1)]);
    assert_eq!(variants[1].origins, distinct.origins);
    assert!(allocations <= 4, "{allocations} allocations");
}

#[test]
fn lookup_disjoint_keys_need_complete_relation_and_column_proofs() {
    use super::lookups::{disjoint, independent_suffix};
    for (sql, expected) in [
        ("SELECT id FROM ledger", true),
        ("SELECT * FROM ledger l JOIN notes n ON n.id = l.id", true),
        ("SELECT * FROM ledger l JOIN notes n ON n.id = l.id JOIN notes m ON m.ref = l.id WHERE true", true),
        ("SELECT * FROM ledger l JOIN notes n ON n.id = l.id JOIN NOTES m ON m.ID = l.id WHERE true", false),
        ("SELECT * FROM ledger l JOIN notes n ON n.id = l.id JOIN notes m ON l.id = m.id WHERE true", false),
        ("SELECT * FROM ledger l JOIN notes n USING(id) JOIN notes m USING(id)", false),
        ("SELECT * FROM ledger l JOIN public.ledger m ON m.id = l.id", false),
        ("SELECT * FROM ledger l JOIN \"ledger\" m ON m.id = l.id", false),
        ("SELECT (SELECT x FROM notes), (SELECT y FROM notes)", false),
        ("SELECT * FROM ledger sql_placeholder_1", false),
        ("SELECT * FROM ledger l JOIN", false),
        ("SELECT * FROM ledger l JOIN notes n ON n.id = '", false),
    ] {
        assert_eq!(disjoint(sql, 0), expected, "{sql}");
    }
    assert!(independent_suffix(" AND active", 0));
    assert!(!independent_suffix("IN notes", 0));
    assert!(!independent_suffix(" JOIN notes", 0));
    assert!(!independent_suffix(" sql_placeholder_1", 0));
}

#[test]
fn lookup_disjoint_list_composition_keeps_unknown_pairs_open() {
    fn part(sql: &str) -> Recovered {
        let mut value = Recovered::empty(1);
        value.sql = sql.to_owned();
        value.origins = vec![1; sql.len()];
        value
    }
    fn capped(last: &str) -> Recovered {
        let values = (0..17)
            .map(|index| {
                let mut v = part(if index == 16 { last } else { "visible" });
                v.append_sites.push(index);
                v.line = index + 1;
                v
            })
            .collect();
        let mut variants = bounded(values).unwrap();
        assert_eq!(variants.len(), 16);
        variants.remove(0)
    }
    let list = capped("active AND visible");
    let mut select = part("SELECT id FROM ledger WHERE ");
    select.append_sql(&list);
    assert!(select.variants_truncated && select.lookup.disjoint);
    select.append_sql(&part(" ORDER BY id"));
    assert!(select.lookup.disjoint);
    select.append_sql(&part(" JOIN ledger USING(id)"));
    assert!(!select.lookup.disjoint);
    let mut split = part("SELECT id FROM ledger JO");
    split.append_sql(&list);
    assert!(!split.lookup.disjoint);
    let mut prefix = part("SELECT id FROM ledger WHERE ");
    prefix.append_sql(&capped("EXISTS (SELECT 1 FROM ledger)"));
    assert!(!prefix.lookup.disjoint);
    let pair = capped("SELECT (SELECT id FROM ledger), (SELECT id FROM ledger)");
    assert!(!pair.lookup.disjoint);
    let mut opaque = part("SELECT sql_placeholder_1 WHERE ");
    opaque.append_sql(&list);
    assert!(!opaque.lookup.disjoint);
}
