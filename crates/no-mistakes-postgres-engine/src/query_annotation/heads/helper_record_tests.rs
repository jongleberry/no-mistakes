use super::support::{assert_markers, fixture};

#[test]
fn fresh_helper_records_need_exact_paired_reads_and_stable_source() {
    let (source, _, heads) = fixture("helper-records.mts");
    assert_eq!(assert_markers(&source, &heads), 19);
    let missing = source.find("read(absent.text").unwrap() as u32;
    let unmarked = source.find("read(unmarked.text").unwrap() as u32;
    for start in [missing, unmarked] {
        assert_eq!(
            heads
                .calls
                .iter()
                .find(|(span, _)| span.0 == start)
                .map(|(_, proof)| *proof),
            Some(super::super::HeadProof::Missing),
        );
    }
}

#[test]
fn immutable_record_text_and_exact_local_destructuring() {
    let (source, _, heads) = fixture("record-text.mts");
    assert_eq!(assert_markers(&source, &heads), 9);
    let missing = source.find("read(missing.text").unwrap() as u32;
    let call = heads
        .calls
        .iter()
        .find(|(span, _)| span.0 == missing)
        .unwrap();
    assert_eq!(*call.1, super::super::HeadProof::Missing);
    let missing = source.find("read(text, values) // low: false").unwrap() as u32;
    let call = heads
        .calls
        .iter()
        .find(|(span, _)| span.0 == missing)
        .unwrap();
    assert_eq!(*call.1, super::super::HeadProof::Missing);
}

#[test]
fn record_text_shapes_require_own_data_fields_and_paired_destructuring() {
    let (source, _, heads) = fixture("record-text-shapes.mts");
    assert_eq!(assert_markers(&source, &heads), 10);
}

#[test]
fn destructured_builder_field_preserves_only_unambiguous_heads() {
    use super::super::HeadProof::{Literal, Missing, Unproven};
    let (source, _, heads) =
        super::support::fixture_in("builder-result", "builder-result.mts", false, false);
    let reads = source.match_indices("read(stmt)").collect::<Vec<_>>();
    for &(start, _) in reads.iter().rev().take(2) {
        assert!(
            heads
                .calls
                .contains_key(&(start as u32, (start + "read(stmt)".len()) as u32)),
            "trusted-append continuation case must use the helper-record proof"
        );
    }
    let proofs = reads
        .iter()
        .map(|(start, _)| {
            heads
                .calls
                .get(&(*start as u32, (*start + "read(stmt)".len()) as u32))
                .copied()
                .unwrap_or(Unproven)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        proofs,
        [
            Literal, Literal, Literal, Literal, Literal, Literal, Literal, Unproven, Literal,
            Unproven, Unproven, Unproven, Unproven, Unproven, Unproven, Unproven, Missing,
            Unproven, Unproven, Literal, Unproven, Unproven,
        ]
    );
}

#[test]
fn record_siblings_require_one_stable_builder_binding() {
    let (source, _, heads) = fixture("record-siblings.mts");
    assert_eq!(assert_markers(&source, &heads), 7);
}
