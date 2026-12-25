//! Arguments that only hand over a value, so no SQL can run with them.
//!
//! A name counts only when the file binds it once, so no parameter or local can
//! stand in for the import or collection it names.

use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingIdentifier, CallExpression, Expression, ImportDeclaration, ImportDeclarationSpecifier,
    Program, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

const ASSERT_MODULES: [&str; 5] = [
    "assert",
    "assert/strict",
    "node:assert",
    "node:assert/strict",
    "http-assert",
];
const COLLECTIONS: [&str; 4] = ["Map", "Set", "WeakMap", "WeakSet"];
/// Methods whose first argument is only compared as a key.
const KEYED: [&str; 4] = ["get", "has", "set", "delete"];

/// Receiver, method and the argument spans of a call.
type Call = (String, Option<String>, Vec<(u32, u32)>);

#[derive(Default)]
struct Scan {
    bound: FxHashMap<String, usize>,
    asserts: FxHashSet<String>,
    /// Each `const` built by a collection constructor, with that constructor.
    collections: FxHashMap<String, &'static str>,
    calls: Vec<Call>,
}

pub(super) fn value_uses(program: &Program<'_>) -> FxHashSet<(u32, u32)> {
    let mut scan = Scan::default();
    scan.visit_program(program);
    let once = |name: &str| scan.bound.get(name) == Some(&1);
    let mut out = FxHashSet::default();
    for (name, method, arguments) in &scan.calls {
        if scan.asserts.contains(name)
            && once(name)
            && method.as_deref().is_none_or(|method| method == "ok")
        {
            out.extend(arguments);
        } else if once(name)
            && method.as_deref().is_some_and(|m| KEYED.contains(&m))
            && scan
                .collections
                .get(name)
                .is_some_and(|made| !scan.bound.contains_key(*made))
        {
            out.extend(arguments.first());
        }
    }
    out
}

impl<'a> Visit<'a> for Scan {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        *self.bound.entry(id.name.to_string()).or_default() += 1;
    }

    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        let module = no_mistakes_ts_facts::ast::js_literal(&decl.source);
        if ASSERT_MODULES.contains(&module.as_ref()) {
            for specifier in decl.specifiers.iter().flatten() {
                let asserts = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        matches!(named.imported.name().as_ref(), "ok" | "strict")
                    }
                    _ => true,
                };
                if asserts {
                    self.asserts.insert(specifier.local().name.to_string());
                }
            }
        }
        walk::walk_import_declaration(self, decl);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind == VariableDeclarationKind::Const {
            for declarator in &decl.declarations {
                let (Some(id), Some(Expression::NewExpression(made))) = (
                    declarator.id.get_binding_identifier(),
                    declarator.init.as_ref().map(unwrap_ts_wrappers),
                ) else {
                    continue;
                };
                let Expression::Identifier(constructor) = &made.callee else {
                    continue;
                };
                if let Some(kind) = COLLECTIONS.iter().find(|kind| constructor.name == **kind) {
                    self.collections.insert(id.name.to_string(), kind);
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) => Some((id.name.to_string(), None)),
            Expression::StaticMemberExpression(member) => {
                match unwrap_ts_wrappers(&member.object) {
                    Expression::Identifier(id) => {
                        Some((id.name.to_string(), Some(member.property.name.to_string())))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some((name, method)) = callee {
            let arguments = call
                .arguments
                .iter()
                .filter_map(|argument| argument.as_expression())
                .map(|argument| (argument.span().start, argument.span().end))
                .collect();
            self.calls.push((name, method, arguments));
        }
        walk::walk_call_expression(self, call);
    }
}
