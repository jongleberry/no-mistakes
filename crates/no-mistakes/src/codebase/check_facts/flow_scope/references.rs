use super::super::CheckFileFacts;
use crate::playwright::test_flow::{FileFacts, Statement, TestBody, Value};
use no_mistakes_playwright::schema::ImportRef;
use oxc_semantic::SymbolId;
use std::collections::BTreeSet;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Key {
    Spec,
    Export(Role, String),
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Role {
    Registrar,
    Assertion,
    Class,
}

type Emit<'a> = dyn FnMut(&str, Key) + 'a;

fn import(reference: &ImportRef, role: Role, emit: &mut Emit<'_>) {
    emit(
        &reference.specifier,
        Key::Export(role, reference.name.to_string()),
    );
}

pub(super) fn visit(facts: &CheckFileFacts, key: Key, mut emit: impl FnMut(&str, Key)) {
    let flow = facts.playwright_test_flow.as_ref();
    let mut callees = Vec::new();
    let Key::Export(role, name) = key else {
        for test in flow.into_iter().flat_map(|flow| &flow.tests) {
            if test.registrar_factory {
                continue;
            }
            import(&test.registrar, Role::Registrar, &mut emit);
            for suite in &test.smoke_suites {
                import(suite, Role::Registrar, &mut emit);
            }
            if let TestBody::Statements(body) = &test.body {
                statements(body, &mut emit, &mut callees);
            }
        }
        functions(flow, callees, &mut emit);
        return;
    };
    let Some(binding) = facts
        .ts
        .exported_bindings
        .iter()
        .find(|b| b.exported == name)
    else {
        // Every star candidate matters for ambiguity, except for default exports.
        if name != "default" {
            for specifier in &facts.ts.star_reexport_specifiers {
                emit(specifier, Key::Export(role, name.clone()));
            }
        }
        return;
    };
    if let Some(specifier) = &binding.specifier {
        emit(specifier, Key::Export(role, binding.local.clone()));
    } else if let Some(binding) = facts
        .ts
        .imported_bindings
        .iter()
        .find(|b| !b.is_type_only && b.local == binding.local)
    {
        emit(
            &binding.specifier,
            Key::Export(role, binding.imported.clone()),
        );
    } else {
        match role {
            Role::Registrar => {
                if let Some(init) = facts
                    .fixture_initializers
                    .as_ref()
                    .and_then(|f| f.values.get(&binding.local))
                {
                    if init.preserves_flow_registrar() {
                        emit(
                            &init.import.specifier,
                            Key::Export(role, init.import.name.to_string()),
                        );
                    }
                }
            }
            Role::Class => {
                if let Some(class) = flow.and_then(|f| f.classes.get(&binding.local)) {
                    for field in class.fields.values() {
                        value(field, &mut emit, &mut callees);
                    }
                    for body in class.methods.values().flatten() {
                        statements(body, &mut emit, &mut callees);
                    }
                    functions(flow, callees, &mut emit);
                }
            }
            // A called import is collected with this role, like `expect`.
            Role::Assertion => {
                let local = binding.local.as_str();
                if let Some(Ok(function)) = flow.and_then(|f| f.functions.get(local)) {
                    statements(&function.body, &mut emit, &mut callees);
                    functions(flow, callees, &mut emit);
                }
            }
        }
    }
}

fn statements(body: &[Statement], emit: &mut Emit<'_>, callees: &mut Vec<SymbolId>) {
    for statement in body {
        match statement {
            Statement::Bind(_, _, v) | Statement::Call(_, v) => value(v, emit, callees),
            Statement::Return(_, v) | Statement::Throw(_, v) => {
                value(v, emit, callees);
                break;
            }
            Statement::ReturnVoid => break,
            Statement::If {
                consequent,
                alternate,
                ..
            } => {
                statements(consequent, emit, callees);
                if let Some(alternate) = alternate {
                    statements(alternate, emit, callees);
                }
            }
            Statement::Loop { body, .. } => statements(body, emit, callees),
            Statement::Switch { cases, .. } => {
                for case in cases {
                    statements(&case.body, emit, callees);
                }
            }
            Statement::Try {
                block,
                handler,
                finalizer,
                ..
            } => {
                statements(block, emit, callees);
                if let Some(handler) = handler {
                    statements(handler, emit, callees);
                }
                if let Some(finalizer) = finalizer {
                    statements(finalizer, emit, callees);
                }
            }
        }
    }
}

fn value(v: &Value, emit: &mut Emit<'_>, callees: &mut Vec<SymbolId>) {
    match v {
        Value::Import(reference) => import(reference, Role::Assertion, emit),
        Value::Member(owner, _) | Value::Spread(owner) | Value::Await(owner) => {
            value(owner, emit, callees);
        }
        Value::PromiseAll(elements, _) => elements.iter().for_each(|el| value(el, emit, callees)),
        Value::Container(container) => {
            let fields = container.record.iter().flatten().map(|(_, f)| f);
            for item in container.elements.iter().flatten().chain(fields) {
                value(item, emit, callees);
            }
        }
        Value::Call(callee, args, _) | Value::New(callee, args) => {
            match (v, callee.as_ref()) {
                (Value::Call(..), Value::Binding(symbol)) => callees.push(*symbol),
                (Value::New(..), Value::Import(reference)) => import(reference, Role::Class, emit),
                _ => {}
            }
            if matches!(v, Value::Call(..)) {
                value(callee, emit, callees);
            }
            args.iter().for_each(|arg| value(arg, emit, callees));
        }
        _ => {}
    }
}

/// Follows the calls of functions declared in the same file, each once.
fn functions(flow: Option<&FileFacts>, mut callees: Vec<SymbolId>, emit: &mut Emit<'_>) {
    let Some(flow) = flow else { return };
    let mut seen = BTreeSet::new();
    while let Some(symbol) = callees.pop() {
        let binding = flow.names.get(&symbol).filter(|(_, top_level)| *top_level);
        let Some((name, _)) = binding.filter(|(name, _)| seen.insert(name.clone())) else {
            continue;
        };
        if let Some(Ok(function)) = flow.functions.get(name) {
            statements(&function.body, emit, &mut callees);
        }
    }
}
