use conflicting_layout::shared::VALUE;

#[test]
fn conflicting_source_files_do_not_supply_subject_evidence() {
    assert_eq!(VALUE, 1);
}
