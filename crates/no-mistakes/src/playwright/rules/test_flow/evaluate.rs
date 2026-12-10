use super::{finding, module::Modules, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashMap;
use crate::playwright::test_flow::Class;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;
mod failures;
mod frame;
use failures::{report_failure, report_source_failure};

const MAX_OBJECT_EXPANSIONS: usize = 256;

#[derive(Clone)]
enum Runtime<'a> {
    Other,
    Context,
    Page(u32),
    Locator(u32),
    FrameLocator(u32),
    Keyboard(u32),
    Mouse(u32),
    Object(Rc<Object<'a>>),
    Expect,
    Assertion(Option<(u32, bool)>),
    Boolean(bool),
    Options(Option<bool>),
    ContainerWithFixture { trial: Option<bool> },
}

struct Object<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: FxHashMap<&'a str, Runtime<'a>>,
    params: FxHashMap<SymbolId, Runtime<'a>>,
}

#[derive(Default)]
struct Effects {
    cross_file: bool,
    navigates: bool,
    acts: bool,
    uncertain_action: Option<u32>,
    next_page: u32,
    object_expansions: usize,
    pending: FxHashMap<u32, u32>,
    unchecked: Vec<u32>,
}

impl Effects {
    fn failure_reason(&self, statement: u32, reason: &str) -> String {
        if self.object_expansions > MAX_OBJECT_EXPANSIONS {
            return format!("exceeded the page-object evaluation limit of {MAX_OBJECT_EXPANSIONS}");
        }
        format!("{reason} at the statement on line {statement}")
    }
}

struct Frame<'a> {
    file: &'a Path,
    bindings: FxHashMap<SymbolId, Runtime<'a>>,
    object: Option<Rc<Object<'a>>>,
    call_line: Option<u32>,
    depth: u8,
}

pub(super) fn check_file(
    root: &Path,
    file: &Path,
    facts: &CheckFactMap,
    graph: &DepGraph,
    session: &AnalysisSession,
    sources: &SourceStore,
) -> Vec<RuleFinding> {
    let Some(prepared) = facts.ts.get(file) else {
        report_source_failure(
            session,
            sources,
            file,
            "prepared Playwright spec facts are unavailable",
        );
        return Vec::new();
    };
    let Some(module) = prepared.playwright_test_flow.as_ref() else {
        if let Some(error) = prepared.parse_error.as_deref() {
            report_source_failure(session, sources, file, error);
        }
        return Vec::new();
    };
    let modules = Modules { facts, graph };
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
                    root,
                    session,
                    sources,
                    file,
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
            if test.page.is_some() || test.context.is_some() {
                report_failure(
                    root,
                    session,
                    sources,
                    file,
                    test.line,
                    "could not lower the test callback to supported statements",
                    &mut findings,
                );
            }
            continue;
        };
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
        };
        if let Some(context) = test.context {
            frame.bindings.insert(context, Runtime::Context);
        }
        if let Err((statement, reason)) = frame.run(body, &modules, &mut effects) {
            report_failure(
                root,
                session,
                sources,
                file,
                test.line,
                &effects.failure_reason(statement, reason),
                &mut findings,
            );
            continue;
        }
        if !effects.cross_file {
            continue;
        }
        findings.extend(effects.unchecked.iter().chain(effects.pending.values()).copied().map(|line| {
            finding(root, file, line, "Add an awaited web-first assertion on the destination before the next navigation on that page or the end of the test.")
        }));
        if effects.navigates
            && !effects.acts
            && !test.smoke
            && !test
                .smoke_suites
                .iter()
                .any(|suite| modules.registrar(file, suite) == Ok(true))
        {
            if let Some(line) = effects.uncertain_action {
                report_failure(
                    root,
                    session,
                    sources,
                    file,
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
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
