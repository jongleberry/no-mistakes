//! Parameters that may hold the transaction a function opens.

use super::super::resolve::for_each_bound_name;
use super::super::resolve::functions::reassigned::for_each_assigned_name;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BindingPattern, CallExpression, Function,
    IdentifierReference, Program, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;

/// Names that prove nothing as a parameter: assigned later, or used to open a
/// transaction, which may join the one they hold.
pub(super) fn derived_names(program: &Program<'_>, opened: &FxHashSet<u32>) -> FxHashSet<String> {
    let mut scan = Derived {
        opened,
        names: FxHashSet::default(),
        aliases: Vec::new(),
    };
    scan.visit_program(program);
    let Derived {
        mut names, aliases, ..
    } = scan;
    let mut known = usize::MAX;
    while known != names.len() {
        known = names.len();
        for (alias, sources) in &aliases {
            if names.contains(alias) {
                names.extend(sources.iter().cloned());
            }
        }
    }
    names
}

struct Derived<'o> {
    opened: &'o FxHashSet<u32>,
    names: FxHashSet<String>,
    /// Each declared name with the names in its value.
    aliases: Vec<(String, Vec<String>)>,
}

impl<'a> Visit<'a> for Derived<'_> {
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        for declarator in &declaration.declarations {
            let Some(init) = &declarator.init else {
                continue;
            };
            let sources = References::of(|scan| scan.visit_expression(init));
            let opens = matches!(&declarator.id, BindingPattern::BindingIdentifier(id)
                if self.opened.contains(&id.span.start));
            if opens {
                self.names.extend(sources.iter().cloned());
            }
            for_each_bound_name(&declarator.id, &mut |name| {
                // A `var` can write to the parameter of the same name.
                if declaration.kind == VariableDeclarationKind::Var {
                    self.names.insert(name.to_owned());
                }
                self.aliases.push((name.to_owned(), sources.clone()));
            });
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        for_each_assigned_name(&assignment.left, &mut |name| {
            self.names.insert(name.to_owned());
        });
        self.names.extend(References::of(|scan| {
            scan.visit_expression(&assignment.right);
        }));
        walk::walk_assignment_expression(self, assignment);
    }

    // `beginTransaction(outer, async (tx) => ...)`
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let span = call.span();
        if self
            .opened
            .iter()
            .any(|start| span.start <= *start && *start < span.end)
        {
            self.names.extend(References::of(|scan| {
                walk::walk_call_expression(scan, call);
            }));
        }
        walk::walk_call_expression(self, call);
    }
}

/// The names an expression reads, outside the functions it creates.
#[derive(Default)]
struct References(Vec<String>);

impl References {
    fn of(visit: impl FnOnce(&mut Self)) -> Vec<String> {
        let mut scan = Self::default();
        visit(&mut scan);
        scan.0
    }
}

impl<'a> Visit<'a> for References {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.0.push(id.name.to_string());
    }
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}
