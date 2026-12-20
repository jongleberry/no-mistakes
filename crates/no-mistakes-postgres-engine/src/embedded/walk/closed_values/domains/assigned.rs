//! Resolve writes after collecting declarations, including hoisted vars and
//! captures of bindings declared later. The Oxc walk supplies lexical scopes.
use super::unwrap_ts_wrappers;
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    AssignmentExpression, Expression, ForInStatement, ForOfStatement, ForStatementLeft, Program,
    SimpleAssignmentTarget, UpdateExpression, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

#[derive(Default)]
struct Scope {
    parent: usize,
    var: usize,
    names: FxHashSet<String>,
    writes: FxHashSet<String>,
}

#[derive(Default)]
pub(super) struct Assigned {
    scopes: Vec<Scope>,
    pub(super) effects: std::collections::BTreeSet<u32>,
    sites: FxHashMap<u32, usize>,
    current: usize,
    pending: Vec<(usize, String)>,
}

impl Assigned {
    pub(super) fn collect(program: &Program<'_>) -> Self {
        let mut assigned = Self::default();
        assigned.visit_program(program);
        for (scope, name) in std::mem::take(&mut assigned.pending) {
            let owner = assigned.owner(scope, &name);
            assigned.scopes[owner].writes.insert(name);
        }
        assigned
    }

    fn owner(&self, mut scope: usize, name: &str) -> usize {
        // Unresolved writes share a conservative file-level fallback.
        while scope != 0 && !self.scopes[scope].names.contains(name) {
            scope = self.scopes[scope].parent;
        }
        scope
    }

    pub(super) fn contains(&self, name: &str, position: u32) -> bool {
        self.sites
            .get(&position)
            .is_none_or(|&scope| self.scopes[self.owner(scope, name)].writes.contains(name))
    }

    fn bind(&mut self, scope: usize, pattern: &oxc_ast::ast::BindingPattern<'_>) {
        crate::embedded::walk::resolve::for_each_bound_name(pattern, &mut |name| {
            self.scopes[scope].names.insert(name.to_owned());
        });
    }

    fn write(&mut self, name: &str) {
        self.pending.push((self.current, name.to_owned()));
    }
}

impl<'a> Visit<'a> for Assigned {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        let index = self.scopes.len();
        let var = if index == 0 || flags.is_var() {
            index
        } else {
            self.scopes[self.current].var
        };
        self.scopes.push(Scope {
            parent: self.current,
            var,
            ..Scope::default()
        });
        self.current = index;
    }

    fn leave_scope(&mut self) {
        self.current = self.scopes[self.current].parent;
    }

    fn enter_node(&mut self, kind: AstKind<'a>) {
        // Record completion, so a projection's own map call cannot invalidate
        // its receiver. A function body runs only when called.
        if matches!(
            kind,
            AstKind::CallExpression(_)
                | AstKind::AwaitExpression(_)
                | AstKind::NewExpression(_)
                | AstKind::TaggedTemplateExpression(_)
        ) && self.scopes[self.current].var == 0
        {
            use oxc_span::GetSpan;
            self.effects.insert(kind.span().end);
        }
        let position = match kind {
            AstKind::CallExpression(call) => call.span.start,
            AstKind::IfStatement(branch) => branch.span.start,
            AstKind::SwitchStatement(switch) => switch.span.start,
            AstKind::FormalParameter(param) => return self.bind(self.current, &param.pattern),
            AstKind::FormalParameterRest(param) => {
                return self.bind(self.current, &param.rest.argument)
            }
            AstKind::CatchParameter(param) => return self.bind(self.current, &param.pattern),
            _ => return,
        };
        self.sites.insert(position, self.current);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        for_each_assigned_name(&assign.left, &mut |name| {
            self.write(name);
        });
        walk::walk_assignment_expression(self, assign);
    }
    // `var` may be declared twice in one function, so an initializer writes the
    // same binding. `let` and `const` cannot repeat, so they only shadow.
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let var = declaration.kind == VariableDeclarationKind::Var;
        let owner = if var {
            self.scopes[self.current].var
        } else {
            self.current
        };
        for declarator in &declaration.declarations {
            self.bind(owner, &declarator.id);
        }
        if var {
            for declarator in declaration.declarations.iter().filter(|d| d.init.is_some()) {
                crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
                    self.write(name);
                });
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }
    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        match &update.argument {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.write(id.name.as_str());
            }
            target => {
                if let Some(Expression::Identifier(id)) =
                    target.get_expression().map(unwrap_ts_wrappers)
                {
                    self.write(id.name.as_str());
                }
            }
        }
        walk::walk_update_expression(self, update);
    }
    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_of_statement(self, statement);
    }
    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_in_statement(self, statement);
    }
}

impl Assigned {
    fn loop_target(&mut self, left: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(declaration) = left {
            if declaration.kind == VariableDeclarationKind::Var {
                for declarator in &declaration.declarations {
                    crate::embedded::walk::resolve::for_each_bound_name(
                        &declarator.id,
                        &mut |name| {
                            self.write(name);
                        },
                    );
                }
            }
        }
        if let Some(target) = left.as_assignment_target() {
            for_each_assigned_name(target, &mut |name| {
                self.write(name);
            });
        }
    }
}
