use super::policy::{FlowPolicy, TemplateSegment};
use super::{failures, Modules};
use crate::test_flow::{Class, Statement, Test};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc, sync::Arc};

mod call;
mod eval;
mod expr;
mod template;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NavCount {
    Exact(usize),
    Unbounded,
}

impl NavCount {
    pub(super) fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.saturating_add(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn max(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.max(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn repeat_loop(self) -> Self {
        match self {
            Self::Exact(0) => Self::Exact(0),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn exceeds(self, limit: usize) -> bool {
        match self {
            Self::Exact(count) => count > limit,
            Self::Unbounded => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PathCounts {
    pub continuing: Option<NavCount>,
    pub returned: Option<NavCount>,
}

impl PathCounts {
    fn empty() -> Self {
        Self {
            continuing: Some(NavCount::Exact(0)),
            returned: None,
        }
    }

    fn one(count: NavCount) -> Self {
        Self {
            continuing: Some(count),
            returned: None,
        }
    }

    fn exit(count: NavCount) -> Self {
        Self {
            continuing: None,
            returned: Some(count),
        }
    }

    fn max_any(self) -> NavCount {
        opt_max(self.continuing, self.returned).unwrap_or(NavCount::Exact(0))
    }

    fn then(self, next: Self) -> Self {
        let Some(c) = self.continuing else {
            return self;
        };
        Self {
            continuing: next.continuing.map(|nc| c.add(nc)),
            returned: opt_max(self.returned, next.returned.map(|nr| c.add(nr))),
        }
    }

    fn join(self, other: Self) -> Self {
        Self {
            continuing: opt_max(self.continuing, other.continuing),
            returned: opt_max(self.returned, other.returned),
        }
    }
}

fn opt_max(left: Option<NavCount>, right: Option<NavCount>) -> Option<NavCount> {
    match (left, right) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

#[derive(Clone)]
enum NavValue<'a> {
    Other,
    Context,
    Page,
    Object(Rc<NavObject<'a>>),
    Text(Arc<str>),
    Template(Vec<TemplateSegment>),
    UnknownEvent,
    ContainerWithFixture,
}

struct NavObject<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: FxHashMap<&'a str, NavValue<'a>>,
}

struct NavPass<'a, 'm, 'p> {
    policy: &'p FlowPolicy,
    modules: &'m dyn Modules<'a>,
    object_expansions: usize,
    disallowed_targets: Vec<(u32, String, String)>,
}

#[derive(Clone)]
struct NavFrame<'a> {
    file: &'a Path,
    bindings: FxHashMap<SymbolId, NavValue<'a>>,
    object: Option<Rc<NavObject<'a>>>,
    call_line: Option<u32>,
    depth: u8,
}

pub(super) fn run_nav_pass<'a>(
    root: &Path,
    file: &'a Path,
    test: &'a Test,
    body: &'a [Statement],
    modules: &dyn Modules<'a>,
    policy: &FlowPolicy,
    findings: &mut Vec<RuleFinding>,
) -> Result<(), (u32, &'static str)> {
    let mut pass = NavPass {
        policy,
        modules,
        object_expansions: 0,
        disallowed_targets: Vec::new(),
    };
    let mut frame = NavFrame {
        file,
        bindings: test
            .page
            .into_iter()
            .map(|page| (page, NavValue::Page))
            .collect(),
        object: None,
        call_line: None,
        depth: 0,
    };
    if let Some(context) = test.context {
        frame.bindings.insert(context, NavValue::Context);
    }
    let result = pass.run_block(&mut frame, body);
    for (line, target, pattern) in pass.disallowed_targets {
        findings.push(failures::disallowed_navigation_target(
            root, file, line, &target, &pattern,
        ));
    }
    let counts = result?;
    if let Some(limit) = policy.max_navigations_per_test {
        let total = counts.max_any();
        if total.exceeds(limit) {
            findings.push(failures::too_many_navigations(
                root, file, test.line, total, limit,
            ));
        }
    }
    Ok(())
}
