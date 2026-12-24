//! `NAMES.map(name => format(name)).join(', ')`, where `format` is a function
//! of this module that only builds a text from its arguments.
use super::arrays::consts::declaration;
use super::assigned::Assigned;
use super::derived::{self, Function, Functions, JoinEnv, Root};
use super::uses::Uses;
use super::{unwrap_ts_wrappers, BindingPattern, Declaration, Domains, Expression, Program};
use super::{CallExpression, Statement};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::AstKind;
use oxc_ast_visit::Visit;

/// The joins to read once the module's lists are known to be closed.
pub(super) struct Formatted<'p> {
    functions: Functions<'p>,
    joins: Vec<Join<'p>>,
}

struct Join<'p> {
    call: &'p CallExpression<'p>,
    in_function: bool,
}

/// Finds the joins and counts them as reads of their list or object.
pub(super) fn collect<'p>(
    program: &'p Program<'p>,
    assigned: &Assigned,
    uses: &mut Uses,
) -> Formatted<'p> {
    let mut finder = Finder {
        functions: functions(program),
        assigned,
        depth: 0,
        joins: Vec::new(),
    };
    if !finder.functions.is_empty() {
        finder.visit_program(program);
    }
    for join in &finder.joins {
        uses.note_formatted(join.call);
    }
    Formatted {
        functions: finder.functions,
        joins: finder.joins,
    }
}

fn functions<'p>(program: &'p Program<'p>) -> Functions<'p> {
    let mut found = Functions::default();
    let mut names = FxHashSet::default();
    let mut twice = Vec::new();
    let mut add = |name: &'p str, function: Option<Function<'p>>| {
        if !names.insert(name) {
            twice.push(name);
        }
        if let Some(function) = function {
            found.insert(name, function);
        }
    };
    for statement in &program.body {
        let declared = match statement {
            Statement::FunctionDeclaration(function) => Some(function),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => Some(function),
                _ => None,
            },
            _ => None,
        };
        // An overload has no body and is not a second function.
        if let Some(function) = declared.filter(|function| function.body.is_some()) {
            if let Some(id) = &function.id {
                add(id.name.as_str(), Function::declared(function));
            }
        }
        let constants = declaration(statement).filter(|declaration| declaration.kind.is_const());
        for item in constants
            .iter()
            .flat_map(|constants| &constants.declarations)
        {
            if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&item.id, &item.init) {
                if let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(init) {
                    add(id.name.as_str(), Function::arrow(arrow));
                }
            }
        }
    }
    for name in twice {
        found.remove(name);
    }
    found
}

struct Finder<'p, 's> {
    functions: Functions<'p>,
    assigned: &'s Assigned,
    depth: usize,
    joins: Vec<Join<'p>>,
}

impl Finder<'_, '_> {
    /// Whether the call reaches one of the functions: no local binding takes
    /// its name here, and nothing assigns to it.
    fn known(&self, call: &CallExpression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(callee)
            if self.functions.contains_key(callee.name.as_str())
                && self.assigned.is_module_binding(&callee.name, call.span.start)
                && !self.assigned.contains(&callee.name, call.span.start))
    }

    fn formats(&self, call: &CallExpression<'_>) -> bool {
        derived::join_receiver(call).is_some_and(|receiver| {
            derived::root(receiver).is_some()
                && derived::chain_has_effects(receiver)
                && !derived::chain_has_other_effects(receiver, &|call| self.known(call))
        })
    }
}

impl<'p> Visit<'p> for Finder<'p, '_> {
    fn enter_node(&mut self, node: AstKind<'p>) {
        match node {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => self.depth += 1,
            AstKind::CallExpression(call) if self.formats(call) => self.joins.push(Join {
                call,
                in_function: self.depth > 0,
            }),
            _ => {}
        }
    }

    fn leave_node(&mut self, node: AstKind<'p>) {
        if matches!(
            node,
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        ) {
            self.depth -= 1;
        }
    }
}

impl Uses {
    fn note_formatted(&mut self, join: &CallExpression<'_>) {
        let Some(receiver) = derived::join_receiver(join) else {
            return;
        };
        match (derived::chain_root(receiver), derived::root(receiver)) {
            (Some(list), _) => {
                self.safe.insert(list.span.start);
            }
            (None, Some(Root::Name(object))) => self.note_object(object),
            _ => {}
        }
    }
}

impl Domains {
    pub(super) fn close_formatted(&mut self, formatted: &Formatted<'_>, source: &str) {
        let mut texts = FxHashMap::default();
        for join in &formatted.joins {
            let span = join.call.span;
            let local = |name: &str| !self.reassigned.is_module_binding(name, span.start);
            let env = JoinEnv {
                strings: &self.module_const_strings,
                objects: &self.module_const_objects,
                object_shadowed: self.object_global_shadowed || local("Object"),
                functions: Some(&formatted.functions),
            };
            // Another module can change an exported list before a function runs.
            let text = derived::join_text(join.call, &self.values, env, source, &|name| {
                local(name) || (join.in_function && self.exported.contains(name))
            });
            texts.extend(text.map(|text| ((span.start, span.end), text)));
        }
        self.joined_calls.extend(texts);
    }
}
