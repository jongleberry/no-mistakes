use super::{Class, FileFacts, TestBody};
use crate::schema::ImportRef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{path::Path, rc::Rc};

mod calls;
mod effects;
mod expr_ops;
use effects::Effects;
mod failures;
pub use failures::finding;
mod follow;
mod frame;
pub(in crate::test_flow) mod handles;
mod helpers;
mod locator;
mod nav_pass;
mod navigation;
mod operations;
mod policy;
pub use policy::{DisallowedTargetPattern, FlowPolicy};
mod runner;
mod trial;

pub const RULE_ID: &str = "playwright-test-flow";

// A log does not read the properties of a supplied object. A spread or
// explicit member read has already been checked when evaluating the argument.
fn check_logged<T: helpers::HelperValue>(
    args: &[T],
    getter_only: fn(&T) -> bool,
    check: fn(&[T]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    for arg in args {
        if let Some(items) = arg.as_sequence() {
            check_logged(items, getter_only, check)?;
        } else if !getter_only(arg) {
            check(std::slice::from_ref(arg))?;
        }
    }
    Ok(())
}

/// Logging a function does not call it. Only results of calls already made
/// can be discarded, including those inside a logged array or object.
fn contains_pending_callback<T: helpers::HelperValue>(value: &T) -> bool {
    value.is_pending_callback()
        || value
            .as_sequence()
            .is_some_and(|items| items.iter().any(contains_pending_callback))
        || value
            .as_record()
            .is_some_and(|record| record.any(contains_pending_callback))
}

pub trait Modules<'a> {
    fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool;
    fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)>;
    fn registrar(&self, importer: &Path, import: &ImportRef) -> Result<bool, &'static str>;
    fn file_facts(&self, _file: &'a Path) -> Option<&'a FileFacts> {
        None
    }
    /// The file and local name an import resolves to.
    fn export(&self, _importer: &'a Path, _import: &ImportRef) -> Option<(&'a Path, &'a str)> {
        None
    }
    fn dynamic(
        &self,
        _file: &'a Path,
        _import: &ImportRef,
    ) -> Result<(&'a Path, &'a str), &'static str> {
        Err("could not resolve the dynamic import")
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
    Imported(&'a Path, &'a str),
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
    Registrar,
    Callback(crate::test_flow::CallbackKind),
    PendingCallback,
    PendingAssertion,
    OpaqueFixture,
    OpaqueAssertion,
    Assertion(Option<(u32, bool)>),
    Boolean(bool),
    Text(std::sync::Arc<str>),
    Number(f64),
    UnknownEvent,
    Options {
        trial: Option<bool>,
        callback: crate::test_flow::CallbackKind,
    },
    ContainerWithFixture {
        getter_only: bool,
        trial: Option<bool>,
    },
    Record(Rc<helpers::Record<Runtime<'a>>>),
    Sequence(Rc<[Runtime<'a>]>),
}

struct Object<'a> {
    file: &'a Path,
    class: &'a Class,
    properties: std::cell::RefCell<FxHashMap<&'a str, Runtime<'a>>>,
    params: FxHashMap<SymbolId, Runtime<'a>>,
}

#[derive(Clone)]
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
        let body = match &test.body {
            TestBody::Statements(body) => body,
            TestBody::Unsupported(err) => {
                let full = failures::describe(err.line, err.reason, None);
                report_failure(test.line, &full, &mut findings);
                continue;
            }
            TestBody::Opaque => {
                report_failure(
                    test.line,
                    "could not lower the test callback to supported statements",
                    &mut findings,
                );
                continue;
            }
        };
        let target = runner::CheckTarget {
            root,
            file,
            module,
            test,
            body,
        };
        runner::check_body(target, modules, policy, &mut findings, &report_failure);
    }
    findings
}

const NON_LITERAL: &str = "the dynamic import needs a string literal without import options";
const OVERRIDE: &str = "could not prove that the override of the imported value was omitted";
