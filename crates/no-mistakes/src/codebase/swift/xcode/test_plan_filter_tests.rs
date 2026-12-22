use super::super::test_plan_match::{
    evaluate_file_against_binding, XcodeFileTestPlanMatch, XcodeTestSelector,
};
use super::super::types::SwiftXcodeBinding;
use super::{parse_filter_entry, parse_target_filter, TestPlanFilterEntry, XcodeTargetTestFilter};
use crate::codebase::swift::{SwiftFileFacts, SwiftTestMethod};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[test]
fn filter_parser_and_merge_handle_valid_and_invalid_identifiers() {
    assert_eq!(
        parse_filter_entry("BillingTests"),
        Some(TestPlanFilterEntry::Class("BillingTests".into()))
    );
    assert_eq!(
        parse_filter_entry("BillingTests/testCharge()"),
        Some(TestPlanFilterEntry::Method {
            class: "BillingTests".into(),
            base_name: "testCharge".into(),
            params: None,
        })
    );
    assert_eq!(
        parse_filter_entry("BillingTests/testCharge"),
        Some(TestPlanFilterEntry::Method {
            class: "BillingTests".into(),
            base_name: "testCharge".into(),
            params: None,
        })
    );
    assert_eq!(
        parse_filter_entry("CheckoutSuite/cancel(reason:)"),
        Some(TestPlanFilterEntry::Method {
            class: "CheckoutSuite".into(),
            base_name: "cancel".into(),
            params: Some("reason:".into()),
        })
    );
    assert_eq!(
        parse_filter_entry("topLevel(_:other:)"),
        Some(TestPlanFilterEntry::TopLevelFunction {
            base_name: "topLevel".into(),
            params: Some("_:other:".into()),
        })
    );
    for invalid in [
        "",
        "   ",
        "A/B/C",
        "Bad-Class",
        "Bad-Class/testA",
        "Class/bad-method",
        "Class/fn(",
        "Class/fn(noColon)",
        "Class/fn(bad-label:)",
    ] {
        assert_eq!(
            parse_filter_entry(invalid),
            None,
            "expected None for {invalid:?}"
        );
    }

    let mut a = XcodeTargetTestFilter {
        selected: Some(BTreeSet::from([TestPlanFilterEntry::Class("A".into())])),
        skipped: BTreeSet::from([
            TestPlanFilterEntry::Class("X".into()),
            TestPlanFilterEntry::Class("Y".into()),
        ]),
        ..Default::default()
    };
    let b = XcodeTargetTestFilter {
        selected: Some(BTreeSet::from([TestPlanFilterEntry::Class("B".into())])),
        skipped: BTreeSet::from([TestPlanFilterEntry::Class("Y".into())]),
        ..Default::default()
    };
    a.merge_with(b);
    assert_eq!(
        a.selected,
        Some(BTreeSet::from([
            TestPlanFilterEntry::Class("A".into()),
            TestPlanFilterEntry::Class("B".into()),
        ]))
    );
    assert_eq!(
        a.skipped,
        BTreeSet::from([TestPlanFilterEntry::Class("Y".into())])
    );
    a.merge_with(XcodeTargetTestFilter::default());
    assert!(a.selected.is_none());
    assert!(a.skipped.is_empty());

    let empty_sel = XcodeTargetTestFilter {
        selected: Some(BTreeSet::new()),
        skipped: BTreeSet::new(),
        ..Default::default()
    };
    assert!(empty_sel.is_empty_selection());

    let mut diags = Vec::new();
    let parsed = parse_target_filter(
        Path::new("ios/Bad.xctestplan"),
        "AppTests",
        None,
        &["A/B/C".to_string(), "ValidTests".to_string()],
        &mut diags,
    );
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("skippedTests"));
    assert_eq!(parsed.skipped.len(), 1);
}

#[test]
fn evaluate_file_covers_skip_only_top_level_and_nested_suites() {
    let mut binding = SwiftXcodeBinding::default();
    let filter = XcodeTargetTestFilter {
        selected: None,
        skipped: BTreeSet::from([
            parse_filter_entry("SkippedTests").unwrap(),
            parse_filter_entry("PartialTests/testMissing()").unwrap(),
            parse_filter_entry("topSkipped()").unwrap(),
        ]),
        ..Default::default()
    };
    binding.target_filters = BTreeMap::from([("AppTests".into(), filter)]);

    let top_file = SwiftFileFacts {
        test_classes: BTreeSet::from(["topKept(".into(), "topSkipped(".into()]),
        test_methods: BTreeSet::from([
            SwiftTestMethod {
                owner: String::new(),
                name: "topKept".into(),
                params: None,
                is_swift_testing: true,
            },
            SwiftTestMethod {
                owner: String::new(),
                name: "topSkipped".into(),
                params: None,
                is_swift_testing: true,
            },
        ]),
        ..Default::default()
    };
    assert_eq!(
        evaluate_file_against_binding(&binding, "AppTests", Some(&top_file)),
        XcodeFileTestPlanMatch::Narrowed(BTreeSet::from([XcodeTestSelector::TopLevel]))
    );

    let partial = SwiftFileFacts {
        test_classes: BTreeSet::from(["PartialTests".into(), "CleanTests".into()]),
        test_methods: BTreeSet::from([SwiftTestMethod {
            owner: "PartialTests".into(),
            name: "testReal".into(),
            params: None,
            is_swift_testing: false,
        }]),
        ..Default::default()
    };
    assert_eq!(
        evaluate_file_against_binding(&binding, "AppTests", Some(&partial)),
        XcodeFileTestPlanMatch::Narrowed(BTreeSet::from([
            XcodeTestSelector::Class("CleanTests".into()),
            XcodeTestSelector::Class("PartialTests".into()),
        ]))
    );

    let nested = SwiftFileFacts {
        test_classes: BTreeSet::from(["PartialTests".into()]),
        has_nested_test_suites: true,
        ..Default::default()
    };
    assert_eq!(
        evaluate_file_against_binding(&binding, "AppTests", Some(&nested)),
        XcodeFileTestPlanMatch::Narrowed(BTreeSet::from([XcodeTestSelector::Class(
            "PartialTests".into()
        )]))
    );
    assert_eq!(
        evaluate_file_against_binding(&binding, "AppTests", None),
        XcodeFileTestPlanMatch::NoRestriction
    );
}
