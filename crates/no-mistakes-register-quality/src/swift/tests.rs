use super::*;

#[test]
fn swift_mask_skips_only_files_missing_the_required_literal() {
    let call = include_str!(
        "../../../../test-cases/rules/swift-no-raw-print/fixture/fail/Qualified.swift"
    );
    let model = include_str!(
        "../../../../test-cases/rules/swift-viewmodel-main-actor/fixture/fail/BareViewModel.swift"
    );
    assert!(mask_candidate(call, "class").is_empty());
    assert!(mask_candidate(model, "print").is_empty());
    assert_eq!(mask_candidate(call, "print"), swift_code_mask(call));
    assert_eq!(mask_candidate(model, "class"), swift_code_mask(model));
}
