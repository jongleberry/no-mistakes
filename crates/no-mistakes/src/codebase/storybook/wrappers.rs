//! Exported values that a call produces, such as `withAuth(Card)`.
mod body;
mod calls;
mod reader;
mod shape;

use crate::fx::FxHashSet;
use crate::react_traits::analyze::components::{is_component_name, is_react_wrapper_callee};
use calls::{arguments, is_list, undeclared_ref, written};
use oxc_ast::ast::{BindingPattern, CallExpression, Declaration, Expression, Program, Statement};
use reader::Reader;
pub(crate) use shape::Shape;
use shape::{Scope, Value};

#[derive(Debug, Clone, Default)]
pub(crate) struct WrapperFacts {
    pub(crate) exports: Vec<WrappedExport>,
    /// Exports of the module that are known to be a component, a component
    /// factory or neither, by public name.
    pub(crate) functions: Vec<(String, Shape)>,
}

/// An export whose initializer is a call that can return a component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WrappedExport {
    pub(crate) name: String,
    /// This file shows that the value is a component.
    pub(crate) component: bool,
    /// The called function as written, for messages.
    pub(crate) wrapper: String,
    /// The called name when this module does not declare it.
    pub(crate) undeclared: Option<String>,
    /// How often the function is called: 2 for `withAuth(options)(Card)`.
    pub(crate) calls: usize,
    /// An argument is a component that this file declares.
    pub(crate) component_argument: bool,
    /// Capitalized arguments that this module does not declare: `Card`, or
    /// `views.Card`.
    pub(crate) undeclared_arguments: Vec<String>,
    /// Non-list calls passed as arguments so cross-module lookup can apply
    /// imported wrapper shapes before counting their arguments.
    pub(crate) argument_calls: Vec<ArgumentCall>,
}

/// A call passed as an argument to a wrapped export, such as `describeView(Card)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArgumentCall {
    pub(crate) undeclared: Option<String>,
    pub(crate) calls: usize,
    pub(crate) component_argument: bool,
    pub(crate) undeclared_arguments: Vec<String>,
    pub(crate) nested_calls: Vec<ArgumentCall>,
}

pub(super) fn extract(program: &Program<'_>) -> WrapperFacts {
    let scope = Scope::module(program);
    let reader = Reader::new(program);
    let mut facts = WrapperFacts::default();
    for (name, value) in exports(program, &scope) {
        let shape = reader.read(value, &scope);
        if let Value::Expression(value) = value {
            if let Expression::CallExpression(call) = value.get_inner_expression() {
                if name == "default" || is_component_name(&name) {
                    facts
                        .exports
                        .extend(wrapped(&reader, &scope, &name, call, shape));
                }
            }
        }
        if matches!(shape, Shape::Component(_) | Shape::Other) {
            facts.functions.push((name, shape));
        }
    }
    facts
}

fn wrapped<'b, 'a>(
    reader: &Reader,
    scope: &Scope<'_, 'b, 'a>,
    name: &str,
    call: &'b CallExpression<'a>,
    shape: Shape,
) -> Option<WrappedExport> {
    // `memo(Card)` and the other React calls are in the component facts.
    if is_react_wrapper_callee(call.callee.get_inner_expression())
        || is_list(call)
        || !matches!(shape, Shape::Unknown | Shape::Component(0))
    {
        return None;
    }
    let mut export = WrappedExport {
        name: name.to_string(),
        component: shape == Shape::Component(0),
        wrapper: String::new(),
        undeclared: None,
        calls: 0,
        component_argument: false,
        undeclared_arguments: Vec::new(),
        argument_calls: Vec::new(),
    };
    let mut target = calls::ArgumentTarget {
        component_argument: &mut export.component_argument,
        undeclared_arguments: &mut export.undeclared_arguments,
        argument_calls: &mut export.argument_calls,
    };
    let mut seen = FxHashSet::default();
    let mut call = call;
    let callee = loop {
        export.calls += 1;
        arguments(reader, scope, call, &mut target, &mut seen);
        match call.callee.get_inner_expression() {
            Expression::CallExpression(inner) => call = inner,
            callee => break callee,
        }
    };
    export.wrapper = written(callee);
    export.undeclared = undeclared_ref(callee, scope);
    Some(export)
}

/// Every exported value with the name that importers use.
fn exports<'b, 'a>(
    program: &'b Program<'a>,
    scope: &Scope<'_, 'b, 'a>,
) -> Vec<(String, Value<'b, 'a>)> {
    let mut found = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(export) => {
                for name in declared_names(&export.declaration) {
                    found.extend(scope.find(name).map(|value| (name.to_string(), value)));
                }
            }
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                for specifier in &export.specifiers {
                    let local = crate::ast::module_export_name(&specifier.local);
                    let public = crate::ast::module_export_name(&specifier.exported).into_owned();
                    found.extend(scope.find(&local).map(|value| (public, value)));
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                let value = shape::default_value(&export.declaration, scope);
                found.extend(value.map(|value| ("default".to_string(), value)));
            }
            _ => {}
        }
    }
    found
}

fn declared_names<'b>(declaration: &'b Declaration<'_>) -> Vec<&'b str> {
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            function.id.iter().map(|id| id.name.as_str()).collect()
        }
        Declaration::VariableDeclaration(vars) => vars
            .declarations
            .iter()
            .filter_map(|var| match &var.id {
                BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}
