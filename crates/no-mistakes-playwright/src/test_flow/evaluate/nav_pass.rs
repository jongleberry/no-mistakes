use super::helpers::Record;
use super::locator::Location;
use super::policy::{FlowPolicy, TemplateSegment};
use super::{failures, Modules};
use crate::test_flow::{Class, FileFacts, Statement, Test};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

mod args;
mod call;
mod counts;
mod eval;
mod expr;
mod follow;
mod navigation;
mod object;
mod return_value;
mod template;

pub(super) use counts::NavCount;
use counts::{BlockOutcome, PathCounts};
use return_value::ReturnValue;

#[derive(Clone)]
enum NavValue<'a> {
    Other,
    Absent,
    Context,
    Page(u32),
    Locator(Location),
    FrameLocator(Location),
    Keyboard(u32),
    Mouse(u32),
    Object(Rc<NavObject<'a>>),
    Expect,
    Registrar,
    Callback(crate::test_flow::CallbackKind),
    PendingCallback,
    PendingAssertion,
    CallbackContainer(crate::test_flow::CallbackKind),
    OpaqueFixture,
    Assertion,
    Text(Arc<str>),
    Number(f64),
    Template(Vec<TemplateSegment>),
    UnknownEvent,
    ContainerWithFixture { getter_only: bool },
    Record(Rc<Record<NavValue<'a>>>),
    Sequence(Rc<[NavValue<'a>]>),
}

struct NavObject<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: RefCell<FxHashMap<&'a str, NavValue<'a>>>,
    params: FxHashMap<SymbolId, NavValue<'a>>,
}

#[derive(Clone)]
struct NavPass<'a, 'm, 'p> {
    policy: &'p FlowPolicy,
    modules: &'m dyn Modules<'a>,
    // Completed statements on the current path. Successful blocks return
    // their counts normally. A failed follow leaves its prefix for fallback.
    prefix: NavCount,
    next_page: u32,
    object_expansions: usize,
    disallowed_targets: Vec<(u32, String, String, Option<Arc<str>>)>,
    incomplete: Option<Failure>,
    /// The helpers that navigated.
    helpers: std::collections::BTreeSet<Arc<str>>,
    /// The call a failure happened in.
    call: Option<Arc<str>>,
}

/// A statement line, the reason, and the call it happened in.
pub(super) type Failure = (u32, &'static str, Option<Arc<str>>);

impl NavPass<'_, '_, '_> {
    fn note_call(&mut self, name: Option<&Arc<str>>) {
        if self.call.is_none() {
            self.call = name.cloned();
        }
    }

    fn new_page<'a>(&mut self) -> NavValue<'a> {
        let id = self.next_page;
        self.next_page += 1;
        NavValue::Page(id)
    }
}

#[derive(Clone)]
struct NavFrame<'a> {
    file: &'a Path,
    bindings: FxHashMap<SymbolId, NavValue<'a>>,
    object: Option<Rc<NavObject<'a>>>,
    call_line: Option<u32>,
    depth: u8,
    helper: Option<Arc<str>>,
}

pub(super) struct NavTarget<'r, 'a> {
    pub root: &'r Path,
    pub file: &'a Path,
    pub module: &'a FileFacts,
    pub test: &'a Test,
    pub body: &'a [Statement],
}

pub(super) fn run_nav_pass<'a>(
    target: NavTarget<'_, 'a>,
    modules: &dyn Modules<'a>,
    policy: &FlowPolicy,
    findings: &mut Vec<RuleFinding>,
) -> Result<(), Failure> {
    let NavTarget {
        root,
        file,
        module,
        test,
        body,
    } = target;
    let mut pass = NavPass {
        policy,
        modules,
        prefix: NavCount::Exact(0),
        next_page: 1,
        object_expansions: 0,
        disallowed_targets: Vec::new(),
        incomplete: None,
        helpers: Default::default(),
        call: None,
    };
    let mut bindings: FxHashMap<SymbolId, NavValue<'a>> = module
        .const_strings
        .iter()
        .map(|(&id, text)| (id, NavValue::Text(text.clone())))
        .collect();
    if let Some(page) = test.page {
        bindings.insert(page, NavValue::Page(0));
    }
    if let Some(context) = test.context {
        bindings.insert(context, NavValue::Context);
    }
    if let Some(registrar) = test.registrar_binding {
        bindings.insert(registrar, NavValue::Registrar);
    }
    for &fixture in &test.custom_fixtures {
        bindings.insert(fixture, NavValue::OpaqueFixture);
    }
    let mut frame = NavFrame {
        file,
        bindings,
        object: None,
        call_line: None,
        depth: 0,
        helper: None,
    };
    let result = pass.run_block(&mut frame, body);
    for (line, target, pattern, helper) in pass.disallowed_targets {
        findings.push(failures::disallowed_navigation_target(
            root,
            file,
            line,
            &target,
            &pattern,
            helper.as_deref(),
        ));
    }
    let outcome = result.map_err(|(line, reason)| (line, reason, pass.call.take()))?;
    if let Some(limit) = policy.max_navigations_per_test {
        let total = outcome.counts.max_any();
        if total.exceeds(limit) {
            findings.push(failures::too_many_navigations(
                root,
                file,
                test.line,
                total,
                limit,
                &pass.helpers,
            ));
        }
    }
    if let Some(incomplete) = pass.incomplete {
        return Err(incomplete);
    }
    Ok(())
}
