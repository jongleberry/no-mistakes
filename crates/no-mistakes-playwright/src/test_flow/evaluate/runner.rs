use super::{failures, finding, nav_pass, Effects, FlowPolicy, Frame, Modules, Runtime};
use crate::test_flow::{FileFacts, Statement, Test};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) struct CheckTarget<'r, 'a> {
    pub root: &'r Path,
    pub file: &'a Path,
    pub module: &'a FileFacts,
    pub test: &'a Test,
    pub body: &'a [Statement],
}

pub(super) fn check_body<'a>(
    target: CheckTarget<'_, 'a>,
    modules: &dyn Modules<'a>,
    policy: &FlowPolicy,
    findings: &mut Vec<RuleFinding>,
    report_failure: &impl Fn(u32, &str, &mut Vec<RuleFinding>),
) {
    let CheckTarget {
        root,
        file,
        module,
        test,
        body,
    } = target;
    let mut reported_failure = None;
    let mut effects = Effects {
        cross_file: !test.registrar.is_playwright_test(),
        next_page: 1,
        ..Effects::default()
    };
    let mut bindings: no_mistakes_ts_facts::fx::FxHashMap<_, _> = module
        .static_values
        .iter()
        .map(|(&id, val)| (id, super::helpers::static_to_value(val)))
        .collect();
    if let Some(page) = test.page {
        bindings.insert(page, Runtime::Page(0));
    }
    let mut frame = Frame {
        file,
        bindings,
        object: None,
        call_line: None,
        depth: 0,
        helper: None,
        execution: super::expr_ops::Execution::Certain,
    };
    if let Some(context) = test.context {
        frame.bindings.insert(context, Runtime::Context);
    }
    if let Some(registrar) = test.registrar_binding {
        frame.bindings.insert(registrar, Runtime::Registrar);
    }
    for &fixture in &test.custom_fixtures {
        frame.bindings.insert(fixture, Runtime::OpaqueFixture);
    }
    let mut result = frame.run(body, modules, &mut effects);
    if result.is_ok() && effects.cross_file {
        if let Some(failure) = effects.deferred_failure {
            result = Err(failure);
        }
    }
    if effects.cross_file {
        findings.extend(effects.unchecked.iter().map(|(line, helper)| {
            failures::unchecked_navigation(root, file, *line, helper.as_deref())
        }));
        if result.is_ok() {
            let mut pending: Vec<_> = effects.pending.iter().collect();
            pending.sort_by_key(|(page, _)| **page);
            let mut opaque_failure = None;
            for (page, (line, helper)) in pending {
                if let Some(&failure) = effects.maybe_confirmed.get(page) {
                    opaque_failure.get_or_insert(failure);
                } else {
                    findings.push(failures::unchecked_navigation(
                        root,
                        file,
                        *line,
                        helper.as_deref(),
                    ));
                }
            }
            if let Some(failure) = opaque_failure {
                result = Err(failure);
            }
        }
    }
    let needs_action = effects.cross_file
        && effects.navigations > 0
        && !effects.acts
        && !test.smoke
        && !test
            .smoke_suites
            .iter()
            .any(|suite| modules.registrar(file, suite) == Ok(true));
    if let Err((statement, reason)) = result {
        let full = if reason == super::effects::UNKNOWN_CONFIRMATION {
            let reason = if needs_action {
                "could not establish whether the navigation helper confirms the destination or performs a user action"
            } else {
                reason
            };
            failures::describe(
                statement,
                reason,
                effects.opaque_helpers.get(&statement).map(AsRef::as_ref),
            )
        } else {
            effects.failure_reason(statement, reason)
        };
        report_failure(test.line, &full, findings);
        reported_failure = Some(full);
    } else if needs_action {
        if let Some((line, reason, call)) = &effects.uncertain_action {
            let full = failures::describe(*line, reason, call.as_deref());
            report_failure(test.line, &full, findings);
            reported_failure = Some(full);
        } else {
            findings.push(finding(root, file, test.line, "This test navigates without a user action. Add a click, fill, or other user action, or tag the test @smoke."));
        }
    }
    if !policy.is_default() {
        let nav_target = nav_pass::NavTarget {
            root,
            file,
            module,
            test,
            body,
        };
        if let Err((statement, reason, call)) =
            nav_pass::run_nav_pass(nav_target, modules, policy, findings)
        {
            let full = failures::describe(statement, reason, call.as_deref());
            if reported_failure.as_deref() != Some(full.as_str()) {
                report_failure(test.line, &full, findings);
            }
        }
    }
}
