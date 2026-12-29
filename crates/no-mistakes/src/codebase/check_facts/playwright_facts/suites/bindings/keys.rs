use super::{BindingPattern, Declaration, Expression, Program, Statement, VariableDeclaration};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use oxc_ast::ast::{CallExpression, SimpleAssignmentTarget, UnaryExpression};
use oxc_ast_visit::{walk, Visit};

pub(in crate::codebase::check_facts) fn has_options(program: &Program<'_>) -> bool {
    // A module can mutate an imported object without exporting anything.
    if program.body.iter().any(|stmt| {
        matches!(stmt, Statement::ImportDeclaration(import)
        if !import.import_kind.is_type() && import.specifiers.is_some())
    }) {
        let mut writes = PossibleWrite::default();
        writes.visit_program(program);
        if writes.0 {
            return true;
        }
    }
    program.body.iter().filter_map(variables).any(|vars| {
        vars.kind.is_const()
            && vars.declarations.iter().any(|var| {
                matches!(
                    var.init.as_ref().map(Expression::get_inner_expression),
                    Some(Expression::ObjectExpression(_))
                )
            })
    })
}

pub(super) fn key_values(program: &Program<'_>) -> FxHashMap<String, bool> {
    let mut values = fx_map();
    let mut aliases = Vec::new();
    for declaration in program.body.iter().filter_map(variables) {
        if !declaration.kind.is_const() {
            continue;
        }
        for variable in &declaration.declarations {
            let (BindingPattern::BindingIdentifier(binding), Some(init)) =
                (&variable.id, &variable.init)
            else {
                continue;
            };
            match init.get_inner_expression() {
                Expression::StringLiteral(value) => {
                    if let Some(key) = value.value.as_str() {
                        values.insert(
                            binding.name.to_string(),
                            !super::overrides_project_page(key),
                        );
                    }
                }
                Expression::Identifier(source) => {
                    aliases.push((binding.name.to_string(), source.name.to_string()));
                }
                _ => {}
            }
        }
    }
    for _ in 0..aliases.len() {
        let mut changed = false;
        for (target, source) in &aliases {
            if values.contains_key(target) {
                continue;
            }
            if let Some(value) = values.get(source).copied() {
                values.insert(target.clone(), value);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    values
}

fn variables<'a>(statement: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    match statement {
        Statement::VariableDeclaration(declaration) => Some(declaration),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => Some(declaration),
            _ => None,
        },
        _ => None,
    }
}

// A value import alone cannot change a fixture. Keep this cheaper than
// resolving symbols and propagating aliases, and leave key matching to
// fixture_writes. Computed targets and nested helpers still need that pass.
#[derive(Default)]
struct PossibleWrite(bool);

impl<'a> Visit<'a> for PossibleWrite {
    fn visit_simple_assignment_target(&mut self, _: &SimpleAssignmentTarget<'a>) {
        self.0 = true;
    }

    fn visit_unary_expression(&mut self, node: &UnaryExpression<'a>) {
        if node.operator.is_delete() {
            self.0 = true;
        } else {
            walk::walk_unary_expression(self, node);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // link_arguments treats arguments to an unknown helper as writes.
        // Only semantic analysis can follow aliases and spread arguments.
        let callee = call.callee.get_inner_expression();
        let passes_arguments =
            matches!(callee, Expression::Identifier(_)) && !call.arguments.is_empty();
        if passes_arguments
            || callee.as_member_expression().is_some_and(|member| {
                matches!(member.object().get_inner_expression(),
                Expression::Identifier(id) if matches!(id.name.as_str(), "Object" | "Reflect"))
            })
        {
            self.0 = true;
        } else {
            walk::walk_call_expression(self, call);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
