use super::{Class, FileFacts};
use crate::schema::ImportRef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;
mod effects;
use effects::Effects;
mod failures;
pub use failures::finding;
mod follow;
mod frame;
mod handles;
mod helpers;
mod locator;
mod nav_pass;
mod policy;
pub use policy::{DisallowedTargetPattern, FlowPolicy};
mod trial;

pub const RULE_ID: &str = "playwright-test-flow";

pub trait Modules<'a> {
    fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool;
    fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)>;
    fn registrar(&self, importer: &Path, import: &'a ImportRef) -> Result<bool, &'static str>;
    fn file_facts(&self, _file: &'a Path) -> Option<&'a FileFacts> {
        None
    }
    /// The file and local name an import resolves to.
    fn export(&self, _importer: &'a Path, _import: &ImportRef) -> Option<(&'a Path, &'a str)> {
        None
    }
    fn const_strings(
        &self,
        _file: &'a Path,
    ) -> Option<&'a FxHashMap<SymbolId, std::sync::Arc<str>>> {
        None
    }
}

const MAX_OBJECT_EXPANSIONS: usize = 256;

#[derive(Clone)]
enum Runtime<'a> {
    Other,
    Absent,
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
    Number(f64),
    UnknownEvent,
    Options(Option<bool>),
    ContainerWithFixture { trial: Option<bool> },
    Record(Rc<helpers::Record<Runtime<'a>>>),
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
    helper: Option<std::sync::Arc<str>>,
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
        let mut reported_failure = None;
        if policy::contains_control_flow(body) {
            let reason = "could not lower the test callback to supported statements";
            report_failure(test.line, reason, &mut findings);
            reported_failure = Some(reason.to_string());
        } else {
            let mut effects = Effects {
                cross_file: !test.registrar.is_playwright_test(),
                next_page: 1,
                ..Effects::default()
            };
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
                helper: None,
            };
            if let Some(context) = test.context {
                frame.bindings.insert(context, Runtime::Context);
            }
            let result = frame.run(body, modules, &mut effects);
            if effects.cross_file {
                let settled = effects
                    .unchecked
                    .iter()
                    .chain(effects.pending.values().filter(|_| result.is_ok()));
                findings.extend(settled.map(|(line, helper)| {
                    failures::unchecked_navigation(root, file, *line, helper.as_deref())
                }));
            }
            if let Err((statement, reason)) = result {
                let full = effects.failure_reason(statement, reason);
                report_failure(test.line, &full, &mut findings);
                reported_failure = Some(full);
            } else if effects.cross_file
                && effects.navigations > 0
                && !effects.acts
                && !test.smoke
                && !test
                    .smoke_suites
                    .iter()
                    .any(|suite| modules.registrar(file, suite) == Ok(true))
            {
                if let Some((line, reason, call)) = &effects.uncertain_action {
                    let full = failures::describe(*line, reason, call.as_deref());
                    report_failure(test.line, &full, &mut findings);
                    reported_failure = Some(full);
                } else {
                    findings.push(finding(root, file, test.line, "This test navigates without a user action. Add a click, fill, or other user action, or tag the test @smoke."));
                }
            }
        }
        if !policy.is_default() {
            let target = nav_pass::NavTarget {
                root,
                file,
                module,
                test,
                body,
            };
            if let Err((statement, reason, call)) =
                nav_pass::run_nav_pass(target, modules, policy, &mut findings)
            {
                let full = failures::describe(statement, reason, call.as_deref());
                if reported_failure.as_deref() != Some(full.as_str()) {
                    report_failure(test.line, &full, &mut findings);
                }
            }
        }
    }
    findings
}
