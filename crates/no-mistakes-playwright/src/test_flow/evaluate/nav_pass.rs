use super::locator::Location;
use super::policy::{FlowPolicy, TemplateSegment};
use super::{failures, Modules};
use crate::test_flow::{Class, FileFacts, Statement, Test};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

mod call;
mod counts;
mod eval;
mod expr;
mod object;
mod template;

pub(super) use counts::NavCount;
use counts::{BlockOutcome, PathCounts, ReturnValue};

#[derive(Clone)]
enum NavValue<'a> {
    Other,
    Context,
    Page(u32),
    Locator(Location),
    FrameLocator(Location),
    Keyboard(u32),
    Mouse(u32),
    Object(Rc<NavObject<'a>>),
    Expect,
    Assertion,
    Text(Arc<str>),
    Number(f64),
    Template(Vec<TemplateSegment>),
    UnknownEvent,
    ContainerWithFixture,
}

struct NavObject<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: RefCell<FxHashMap<&'a str, NavValue<'a>>>,
    params: FxHashMap<SymbolId, NavValue<'a>>,
}

struct NavPass<'a, 'm, 'p> {
    policy: &'p FlowPolicy,
    modules: &'m dyn Modules<'a>,
    next_page: u32,
    object_expansions: usize,
    disallowed_targets: Vec<(u32, String, String)>,
    incomplete: Option<(u32, &'static str)>,
}

impl NavPass<'_, '_, '_> {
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
) -> Result<(), (u32, &'static str)> {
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
        next_page: 1,
        object_expansions: 0,
        disallowed_targets: Vec::new(),
        incomplete: None,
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
    let mut frame = NavFrame {
        file,
        bindings,
        object: None,
        call_line: None,
        depth: 0,
    };
    let result = pass.run_block(&mut frame, body);
    for (line, target, pattern) in pass.disallowed_targets {
        findings.push(failures::disallowed_navigation_target(
            root, file, line, &target, &pattern,
        ));
    }
    let outcome = result?;
    if let Some(limit) = policy.max_navigations_per_test {
        let total = outcome.counts.max_any();
        if total.exceeds(limit) {
            findings.push(failures::too_many_navigations(
                root, file, test.line, total, limit,
            ));
        }
    }
    if let Some(incomplete) = pass.incomplete {
        return Err(incomplete);
    }
    Ok(())
}
