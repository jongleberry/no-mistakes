#[test]
fn selector_map_reads_keep_only_the_named_candidate() {
    let reads = super::tests::read_both("member-reads.tsx", "member-ids.ts");
    let values: Vec<_> = reads
        .iter()
        .map(|(line, text, how)| (*line, text.as_str(), how.rsplit(' ').next().unwrap()))
        .collect();
    assert_eq!(
        values,
        [
            (5, "local-save", "Partial"),
            (6, "local-save", "Partial"),
            (7, "remote-save", "Partial"),
            (8, "remote-save", "Partial"),
            (9, "shared-save", "Partial"),
            (10, "shared-save", "Partial"),
        ]
    );
}
