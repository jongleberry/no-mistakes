use super::{finding, module::Modules};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::RuleFinding;
use crate::fx::FxHashMap;
use crate::playwright::test_flow::{Class, Statement, Value};
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;

#[derive(Clone)]
enum Runtime<'a> {
    Other,
    Context,
    Page(u32),
    Locator(u32),
    Object(Rc<Object<'a>>),
    Expect,
    Assertion(Option<(u32, bool)>),
    Trial,
}

struct Object<'a> {
    file: &'a Path,
    class: &'a Class,
    pages: FxHashMap<&'a str, u32>,
}

#[derive(Default)]
struct Effects {
    cross_file: bool,
    navigates: bool,
    acts: bool,
    next_page: u32,
    pending: FxHashMap<u32, u32>,
    unchecked: Vec<u32>,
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
        if frame.run(&test.body, &modules, &mut effects).is_none() || !effects.cross_file {
            continue;
        }
        findings.extend(effects.unchecked.into_iter().chain(effects.pending.into_values()).map(|line| {
            finding(root, file, line, "Add an awaited web-first assertion on the destination before the next navigation on that page or the end of the test.")
        }));
        if effects.navigates && !effects.acts && !test.smoke {
            findings.push(finding(root, file, test.line, "This test navigates without a user action. Add a click, fill, or other user action, or tag the test @smoke."));
        }
    }
    findings
}

impl<'a> Frame<'a> {
    fn run(
        &mut self,
        statements: &[Statement],
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<()> {
        for statement in statements {
            match statement {
                Statement::Bind(id, value) => {
                    let result = self.value(value, self.call_line, modules, effects)?;
                    self.bindings.insert(*id, result);
                }
                Statement::Call(line, value) => {
                    self.value(value, self.call_line.or(Some(*line)), modules, effects)?;
                }
            }
        }
        Some(())
    }

    fn value(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<Runtime<'a>> {
        Some(match value {
            Value::Binding(id) => self.bindings.get(id).cloned().unwrap_or(Runtime::Other),
            Value::Import(import)
                if import.specifier.as_ref() == "@playwright/test"
                    && import.name.as_ref() == "expect" =>
            {
                Runtime::Expect
            }
            Value::This => self.object.clone().map_or(Runtime::Other, Runtime::Object),
            Value::Trial => Runtime::Trial,
            Value::Member(owner, name) => match self.value(owner, line, modules, effects)? {
                Runtime::Object(object) => {
                    if let Some(page) = object.pages.get(name.as_str()) {
                        return Some(Runtime::Page(*page));
                    }
                    let field = object.class.fields.get(name)?;
                    self.in_object(object, line)?
                        .value(field, line, modules, effects)?
                }
                assertion @ Runtime::Assertion(_) if name == "not" => assertion,
                _ => Runtime::Other,
            },
            Value::Call(callee, args, awaited) => {
                self.call(callee, args, *awaited, line, modules, effects)?
            }
            Value::New(import, args) => {
                let (file, class) = modules.class(self.file, import)?;
                let args = self.arguments(args, line, modules, effects)?;
                let pages = class
                    .pages
                    .iter()
                    .filter_map(|(name, index)| {
                        if let Some(Runtime::Page(page)) = args.get(*index) {
                            Some((name.as_str(), *page))
                        } else {
                            None
                        }
                    })
                    .collect::<FxHashMap<_, _>>();
                if pages.is_empty() {
                    return None;
                }
                effects.cross_file = true;
                Runtime::Object(Rc::new(Object { file, class, pages }))
            }
            _ => Runtime::Other,
        })
    }

    fn arguments(
        &self,
        args: &[Value],
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Option<Vec<Runtime<'a>>> {
        args.iter()
            .map(|arg| self.value(arg, line, modules, effects))
            .collect()
    }

    fn in_object(&self, object: Rc<Object<'a>>, line: Option<u32>) -> Option<Self> {
        (self.depth < 16).then(|| Self {
            file: object.file,
            bindings: FxHashMap::default(),
            object: Some(object),
            call_line: line,
            depth: self.depth + 1,
        })
    }
}
