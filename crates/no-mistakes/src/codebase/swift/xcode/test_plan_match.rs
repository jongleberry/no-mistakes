use super::test_plan_filter::{TestPlanFilterEntry, XcodeTargetTestFilter};
use super::types::SwiftXcodeBinding;
use crate::codebase::swift::SwiftFileFacts;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum XcodeTestSelector {
    Class(String),
    Method { class: String, arg: String },
    TopLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum XcodeFileTestPlanMatch {
    AllExcluded,
    NoRestriction,
    Narrowed(BTreeSet<XcodeTestSelector>),
}

pub(crate) fn evaluate_file_against_binding(
    binding: &SwiftXcodeBinding,
    target_name: &str,
    file: Option<&SwiftFileFacts>,
) -> XcodeFileTestPlanMatch {
    if binding.is_test_target_disabled(target_name) {
        return XcodeFileTestPlanMatch::AllExcluded;
    }
    let Some(filter) = binding.target_filters.get(target_name) else {
        return XcodeFileTestPlanMatch::NoRestriction;
    };
    if !filter.is_active() {
        return XcodeFileTestPlanMatch::NoRestriction;
    }
    let Some(file) = file else {
        return XcodeFileTestPlanMatch::NoRestriction;
    };
    if file.is_support || file.filter_blocker.is_some() || file.test_classes.is_empty() {
        return XcodeFileTestPlanMatch::NoRestriction;
    }
    let mut selectors = BTreeSet::new();
    for class_entry in &file.test_classes {
        evaluate_class_entry(filter, file, class_entry, &mut selectors);
    }
    if selectors.is_empty() {
        XcodeFileTestPlanMatch::AllExcluded
    } else {
        XcodeFileTestPlanMatch::Narrowed(selectors)
    }
}

fn evaluate_class_entry(
    filter: &XcodeTargetTestFilter,
    file: &SwiftFileFacts,
    class_entry: &str,
    selectors: &mut BTreeSet<XcodeTestSelector>,
) {
    if let Some(fn_name) = class_entry.strip_suffix('(') {
        let funcs: Vec<_> = file
            .test_methods
            .iter()
            .filter(|m| m.owner.is_empty() && m.name == fn_name)
            .collect();
        if funcs.is_empty()
            || funcs
                .iter()
                .any(|m| filter.allows_top_level(&m.name, m.params.as_deref()))
        {
            selectors.insert(XcodeTestSelector::TopLevel);
        }
        return;
    }
    let class_key = TestPlanFilterEntry::Class(class_entry.to_owned());
    if filter.skipped.contains(&class_key) {
        return;
    }
    let has_whole_class_select = filter
        .selected
        .as_ref()
        .is_none_or(|set| set.contains(&class_key));
    let has_method_select = filter.selected.as_ref().is_some_and(|set| {
        !set.contains(&class_key)
            && set.iter().any(
                |e| matches!(e, TestPlanFilterEntry::Method { class, .. } if class == class_entry),
            )
    });
    if !has_whole_class_select && !has_method_select {
        return;
    }
    let has_method_skip = filter
        .skipped
        .iter()
        .any(|e| matches!(e, TestPlanFilterEntry::Method { class, .. } if class == class_entry));
    if !has_method_select && !has_method_skip {
        selectors.insert(XcodeTestSelector::Class(class_entry.to_owned()));
        return;
    }
    let methods: Vec<_> = file
        .test_methods
        .iter()
        .filter(|m| m.owner == class_entry)
        .collect();
    if file.has_nested_test_suites || methods.is_empty() {
        selectors.insert(XcodeTestSelector::Class(class_entry.to_owned()));
        return;
    }
    let kept: Vec<_> = methods
        .iter()
        .copied()
        .filter(|m| filter.allows_method(class_entry, &m.name, m.params.as_deref()))
        .collect();
    if kept.is_empty() {
        return;
    }
    if !has_method_select && kept.len() == methods.len() {
        selectors.insert(XcodeTestSelector::Class(class_entry.to_owned()));
        return;
    }
    for method in kept {
        selectors.insert(XcodeTestSelector::Method {
            class: class_entry.to_owned(),
            arg: method.xcodebuild_arg(),
        });
    }
}
