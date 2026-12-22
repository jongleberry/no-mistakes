use super::super::CheckFileFacts;
use crate::playwright::test_flow::{Statement, Value};
use no_mistakes_playwright::schema::ImportRef;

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
    let Key::Export(role, name) = key else {
        for test in flow.into_iter().flat_map(|flow| &flow.tests) {
            if test.registrar_factory {
                continue;
            }
            import(&test.registrar, Role::Registrar, &mut emit);
            for suite in &test.smoke_suites {
                import(suite, Role::Registrar, &mut emit);
            }
            if let Some(body) = &test.body {
                statements(body, &mut emit);
            }
        }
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
                    if init.wrappers.is_empty() {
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
                        value(field, &mut emit);
                    }
                    for body in class.methods.values().flatten() {
                        statements(body, &mut emit);
                    }
                }
            }
            Role::Assertion => {}
        }
    }
}

fn statements(body: &[Statement], emit: &mut Emit<'_>) {
    for statement in body {
        match statement {
            Statement::Bind(_, _, v) | Statement::Call(_, v) => value(v, emit),
            Statement::Return(_, v) | Statement::Throw(_, v) => {
                value(v, emit);
                break;
            }
            Statement::ReturnVoid => break,
            Statement::If {
                consequent,
                alternate,
                ..
            } => {
                statements(consequent, emit);
                if let Some(alternate) = alternate {
                    statements(alternate, emit);
                }
            }
            Statement::Loop { body, .. } => statements(body, emit),
            Statement::Switch { cases, .. } => {
                for case in cases {
                    statements(&case.body, emit);
                }
            }
            Statement::Try {
                block,
                handler,
                finalizer,
            } => {
                statements(block, emit);
                if let Some(handler) = handler {
                    statements(handler, emit);
                }
                if let Some(finalizer) = finalizer {
                    statements(finalizer, emit);
                }
            }
        }
    }
}

fn value(v: &Value, emit: &mut Emit<'_>) {
    match v {
        Value::Import(reference) => import(reference, Role::Assertion, emit),
        Value::Member(owner, _) => value(owner, emit),
        Value::Call(_, args, _) | Value::New(_, args) => {
            match v {
                Value::Call(callee, _, _) => value(callee, emit),
                Value::New(Some(reference), _) => import(reference, Role::Class, emit),
                _ => {}
            }
            for arg in args {
                value(arg, emit);
            }
        }
        _ => {}
    }
}
