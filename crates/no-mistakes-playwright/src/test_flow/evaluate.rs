use super::{Class, FileFacts};
use crate::schema::ImportRef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;
mod effects;
mod failures;
pub use failures::finding;
mod frame;
mod locator;
mod policy;
pub use policy::{DisallowedTargetPattern, FlowPolicy};
mod trial;

use effects::Effects;
use policy::{contains_control_flow, NavCount};

pub const RULE_ID: &str = "playwright-test-flow";

pub trait Modules<'a> {
    fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool;
    fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)>;
    fn registrar(&self, importer: &Path, import: &'a ImportRef) -> Result<bool, &'static str>;
}

const MAX_OBJECT_EXPANSIONS: usize = 256;

#[derive(Clone)]
enum Runtime<'a> {
    Other,
    Context,
    Page(u32),
    Locator(locator::Location),
    FrameLocator(locator::Location),
    Keyboard(u32),
    Mouse(u32),
    Object(Rc<Object<'a>>),
    Expect,
    Assertion(Option<(u32, bool)>),
    Boolean(bool),
    Text(std::sync::Arc<str>),
    TemplateText(std::sync::Arc<str>),
    Number(f64),
    UnknownEvent,
    Options(Option<bool>),
    ContainerWithFixture { trial: Option<bool> },
}

struct Object<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: std::cell::RefCell<FxHashMap<&'a str, Runtime<'a>>>,
    params: FxHashMap<SymbolId, Runtime<'a>>,
}

struct Frame<'a> {
    file: &'a Path,
    bindings: FxHashMap<SymbolId, Runtime<'a>>,
    object: Option<Rc<Object<'a>>>,
    call_line: Option<u32>,
    depth: u8,
}

pub fn check_tests<'a>(
    root: &Path,
    file: &'a Path,
    modules: &dyn Modules<'a>,
    module: &'a FileFacts,
    policy: &FlowPolicy,
    report_failure: impl Fn(u32, &str, &mut Vec<RuleFinding>),
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for test in &module.tests {
        let registrar = if test.registrar_factory {
            Err("the registrar returned by an imported factory is unsupported")
        } else {
            modules.registrar(file, &test.registrar)
        };
        match registrar {
            Ok(true) => {}
            Ok(false) => continue,
            Err(_) if test.page.is_none() && test.context.is_none() => continue,
            Err(reason) => {
                report_failure(
                    test.line,
                    &format!(
                        "could not resolve registrar `{}` from `{}`: {reason}",
                        test.registrar.name, test.registrar.specifier
                    ),
                    &mut findings,
                );
                continue;
            }
        }
        let Some(body) = &test.body else {
            if test.opaque_callback || test.page.is_some() || test.context.is_some() {
                report_failure(
                    test.line,
                    "could not lower the test callback to supported statements",
                    &mut findings,
                );
            }
            continue;
        };
        if policy.is_default() && contains_control_flow(body) {
            report_failure(
                test.line,
                "could not lower the test callback to supported statements",
                &mut findings,
            );
            continue;
        }
        let mut effects = Effects::new(policy, !test.registrar.is_playwright_test());
        let mut frame = Frame {
            file,
            bindings: test
                .page
                .into_iter()
                .map(|page| (page, Runtime::Page(0)))
                .collect(),
            object: None,
            call_line: None,
            depth: 0,
        };
        if let Some(context) = test.context {
            frame.bindings.insert(context, Runtime::Context);
        }
        let result = frame.run(body, modules, &mut effects);
        findings.extend(effects.disallowed_targets.iter().map(|entry| {
            failures::disallowed_navigation_target(
                root,
                file,
                entry.line,
                &entry.target,
                &entry.pattern,
            )
        }));
        if let Some(limit) = policy.max_navigations_per_test {
            let count = effects.total_nav_count();
            if count.exceeds(limit) {
                findings.push(failures::too_many_navigations(
                    root, file, test.line, count, limit,
                ));
            }
        }
        if effects.cross_file {
            let settled = effects
                .unchecked
                .iter()
                .chain(effects.pending.values().filter(|_| result.is_ok()));
            findings.extend(settled.map(|&line| failures::unchecked_navigation(root, file, line)));
        }
        if let Err((statement, reason)) = result {
            report_failure(
                test.line,
                &effects.failure_reason(statement, reason),
                &mut findings,
            );
            continue;
        }
        if effects.cross_file
            && effects.navigates
            && (!effects.acts || effects.returned_nav_without_action)
            && !test.smoke
            && !test
                .smoke_suites
                .iter()
                .any(|suite| modules.registrar(file, suite) == Ok(true))
        {
            if let Some(line) = effects.uncertain_action {
                report_failure(
                    test.line,
                    &effects.failure_reason(line, "could not resolve the Playwright trial option"),
                    &mut findings,
                );
            } else {
                findings.push(finding(root, file, test.line, "This test navigates without a user action. Add a click, fill, or other user action, or tag the test @smoke."));
            }
        }
    }
    findings
}
