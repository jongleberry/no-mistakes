use super::{finding, module::Modules, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::RuleFinding;
use crate::fx::FxHashMap;
use crate::playwright::test_flow::Class;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;
mod frame;

const MAX_OBJECT_EXPANSIONS: usize = 256;

#[derive(Clone)]
enum Runtime<'a> {
    Other,
    Context,
    Page(u32),
    Locator(u32),
    Keyboard(u32),
    Mouse(u32),
    Object(Rc<Object<'a>>),
    Expect,
    Assertion(Option<(u32, bool)>),
    Trial,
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
    next_page: u32,
    object_expansions: usize,
    pending: FxHashMap<u32, u32>,
    unchecked: Vec<u32>,
}

impl Effects {
    fn record_limit(&self, session: &AnalysisSession, file: &Path, line: u32) {
        if self.object_expansions > MAX_OBJECT_EXPANSIONS {
            session.record_check_failure(CheckFailure {
                consumer: RULE_ID.into(),
                file: Some(file.to_owned()),
                property: None,
                message: format!(
                    "test on line {} exceeded the page-object evaluation limit of {MAX_OBJECT_EXPANSIONS}",
                    line
                ),
            });
        }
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
) -> Vec<RuleFinding> {
    let Some(module) = facts
        .ts
        .get(file)
        .and_then(|file| file.playwright_test_flow.as_ref())
    else {
        return Vec::new();
    };
    let modules = Modules { facts, graph };
    let mut findings = Vec::new();
    for test in &module.tests {
        if !modules.registrar(file, &test.registrar) {
            continue;
        }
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
        let result = frame.run(&test.body, &modules, &mut effects);
        effects.record_limit(session, file, test.line);
        if result.is_none() || !effects.cross_file {
            continue;
        }
        findings.extend(effects.unchecked.into_iter().chain(effects.pending.into_values()).map(|line| {
            finding(root, file, line, "Add an awaited web-first assertion on the destination before the next navigation on that page or the end of the test.")
        }));
        if effects.navigates
            && !effects.acts
            && !test.smoke
            && !test
                .smoke_suites
                .iter()
                .any(|suite| modules.registrar(file, suite))
        {
            findings.push(finding(root, file, test.line, "This test navigates without a user action. Add a click, fill, or other user action, or tag the test @smoke."));
        }
    }
    findings
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests {
    use super::*;

    #[test]
    fn shared_object_limit_reports_an_incomplete_check() {
        let file = Path::new("orders.ts");
        let class = Class {
            constructor_properties: FxHashMap::default(),
            params: FxHashMap::default(),
            fields: FxHashMap::default(),
            methods: FxHashMap::default(),
        };
        let object = Rc::new(Object {
            file,
            class: &class,
            properties: FxHashMap::default(),
            params: FxHashMap::default(),
        });
        let frame = Frame {
            file,
            bindings: FxHashMap::default(),
            object: None,
            call_line: None,
            depth: 0,
        };
        let mut effects = Effects {
            object_expansions: MAX_OBJECT_EXPANSIONS - 1,
            ..Effects::default()
        };

        let nested = frame
            .in_object(Rc::clone(&object), Some(12), &mut effects)
            .unwrap();
        assert!(nested.in_object(object, Some(12), &mut effects).is_none());
        let session = AnalysisSession::new(None);
        effects.record_limit(&session, file, 12);
        let failures = session.check_failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].consumer, RULE_ID);
        assert_eq!(failures[0].file.as_deref(), Some(file));
        assert!(failures[0].message.contains("test on line 12"));
    }
}
