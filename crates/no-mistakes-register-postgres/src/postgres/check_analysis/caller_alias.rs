//! Direct module-scope evidence that a scalar passed to an imported function
//! came from a tuple field written through a structurally writable alias.
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Declaration, Expression, Function,
    ImportDeclarationSpecifier, Program, Statement, VariableDeclarationKind,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Evidence {
    pub(super) violations: BTreeSet<(String, String, usize)>,
    pub(super) sites: BTreeMap<(String, usize), Vec<(u32, u32)>>,
}

fn name<'a>(expr: &'a Expression<'_>) -> Option<&'a str> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

fn element<'a>(expr: &'a Expression<'_>) -> Option<(&'a str, u64)> {
    let Expression::ComputedMemberExpression(member) = expr else {
        return None;
    };
    let Expression::NumericLiteral(index) = &member.expression else {
        return None;
    };
    Some((name(&member.object)?, index.value.to_bits()))
}

pub(super) fn collect(program: &Program<'_>, enabled: bool) -> Evidence {
    if !enabled {
        return Evidence::default();
    }
    let mut facts = Evidence::default();
    let mut imports = BTreeMap::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(decl) if !decl.import_kind.is_type() => {
                let Some(source) = decl.source.value.as_str() else {
                    continue;
                };
                for spec in decl.specifiers.iter().flatten() {
                    let ImportDeclarationSpecifier::ImportSpecifier(binding) = spec else {
                        continue;
                    };
                    if !binding.import_kind.is_type() {
                        imports.insert(
                            binding.local.name.as_str(),
                            (
                                source,
                                no_mistakes_core::ast::module_export_name(&binding.imported),
                            ),
                        );
                    }
                }
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::FunctionDeclaration(function) = &export.declaration {
                    facts.record_sites(function);
                }
            }
            _ => {}
        }
    }
    if !imports.is_empty() {
        facts.record_calls(program, &imports);
    }
    facts
}

fn direct_call<'a, 'b>(expr: &'a Expression<'b>) -> Option<&'a oxc_ast::ast::CallExpression<'b>> {
    let mut value = expr;
    while let Expression::AwaitExpression(wait) = value {
        value = &wait.argument;
    }
    match value {
        Expression::CallExpression(call) => Some(call),
        _ => None,
    }
}

impl Evidence {
    fn record_calls(
        &mut self,
        program: &Program<'_>,
        imports: &BTreeMap<&str, (&str, std::borrow::Cow<'_, str>)>,
    ) {
        let mut aliases = BTreeMap::new();
        let mut writes = BTreeSet::new();
        for statement in &program.body {
            if let Statement::VariableDeclaration(decl) = statement {
                if decl.kind != VariableDeclarationKind::Const {
                    continue;
                }
                for item in &decl.declarations {
                    let BindingPattern::BindingIdentifier(id) = &item.id else {
                        continue;
                    };
                    let Some(row) = item.init.as_ref().and_then(element) else {
                        continue;
                    };
                    if imports.contains_key(row.0) {
                        aliases.insert(id.name.as_str(), row);
                    }
                }
            }
            let Statement::ExpressionStatement(stmt) = statement else {
                continue;
            };
            if let Expression::AssignmentExpression(write) = &stmt.expression {
                let AssignmentTarget::StaticMemberExpression(member) = &write.left else {
                    continue;
                };
                if let Some(row) = name(&member.object).and_then(|id| aliases.get(id)) {
                    writes.insert((*row, member.property.name.as_str()));
                }
            }
            let Some(call) = direct_call(&stmt.expression) else {
                continue;
            };
            let Some((source, export)) = name(&call.callee).and_then(|id| imports.get(id)) else {
                continue;
            };
            for (index, arg) in call.arguments.iter().enumerate() {
                let Some(Expression::StaticMemberExpression(member)) = arg.as_expression() else {
                    continue;
                };
                let Some(row) = element(&member.object) else {
                    continue;
                };
                if writes.contains(&(row, member.property.name.as_str())) {
                    self.violations
                        .insert((source.to_string(), export.to_string(), index));
                }
            }
        }
    }
    fn record_sites(&mut self, function: &Function<'_>) {
        let (Some(id), Some(body)) = (&function.id, &function.body) else {
            return;
        };
        for statement in &body.statements {
            let expression = match statement {
                Statement::ExpressionStatement(stmt) => Some(&stmt.expression),
                Statement::ReturnStatement(stmt) => stmt.argument.as_ref(),
                _ => None,
            };
            let Some(call) = expression.and_then(direct_call) else {
                continue;
            };
            let Some(Expression::TemplateLiteral(sql)) =
                call.arguments.first().and_then(|a| a.as_expression())
            else {
                continue;
            };
            for (index, parameter) in function.params.items.iter().enumerate() {
                let BindingPattern::BindingIdentifier(binding) = &parameter.pattern else {
                    continue;
                };
                if parameter.type_annotation.is_some()
                    && sql
                        .expressions
                        .iter()
                        .any(|expr| name(expr) == Some(binding.name.as_str()))
                {
                    self.sites
                        .entry((id.name.to_string(), index))
                        .or_default()
                        .push((call.span.start, call.span.end));
                }
            }
        }
    }
}
