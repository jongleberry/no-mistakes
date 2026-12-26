use super::{Candidate, Source};
use oxc_ast::ast::{
    BindingPattern, ClassElement, Declaration, Expression, Function, MethodDefinitionKind, Program,
    PropertyKey, Statement,
};
#[derive(Default)]
struct Navigation(usize);

impl<'a> oxc_ast_visit::Visit<'a> for Navigation {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if call
            .callee
            .get_member_expr()
            .and_then(|m| m.static_property_name())
            .and_then(|key| key.as_str())
            == Some("goto")
        {
            self.0 += 1;
        } else {
            oxc_ast_visit::walk::walk_call_expression(self, call);
        }
    }
}

fn count_visits(function: &Function<'_>) -> usize {
    use oxc_ast_visit::Visit;
    let mut navigation = Navigation::default();
    if let Some(body) = &function.body {
        navigation.visit_function_body(body);
    }
    navigation.0
}

pub(super) fn factory_navigates(
    callee: &Expression<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
) -> bool {
    use oxc_ast::AstKind;
    use oxc_ast_visit::Visit;
    let Some(id) = super::super::symbol(semantic, callee) else {
        return false;
    };
    match semantic.symbol_declaration(id).kind() {
        AstKind::Function(function) => count_visits(function) > 0,
        AstKind::VariableDeclarator(decl) => {
            let Some(
                init @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)),
            ) = decl.init.as_ref().map(Expression::get_inner_expression)
            else {
                return false;
            };
            let mut navigation = Navigation::default();
            navigation.visit_expression(init);
            navigation.0 > 0
        }
        _ => false,
    }
}

pub fn targets<'a>(program: &'a Program<'a>) -> Vec<Candidate<'a>> {
    let mut aliases = std::collections::HashMap::<_, Vec<_>>::new();
    for statement in &program.body {
        let Statement::ExportNamedDeclaration(list) = statement else {
            continue;
        };
        if list.export_kind.is_type() {
            continue;
        }
        for spec in &list.specifiers {
            if !spec.export_kind.is_type() {
                aliases
                    .entry(crate::ast::module_export_name(&spec.local))
                    .or_default()
                    .push(crate::ast::module_export_name(&spec.exported));
            }
        }
    }
    let mut found = Vec::new();
    for statement in &program.body {
        let (declaration, direct) = match statement {
            Statement::ExportDeclaration(export) => (&export.declaration, true),
            _ => {
                let Some(declaration) = statement.as_declaration() else {
                    continue;
                };
                (declaration, false)
            }
        };
        let names = |local: &'a str| {
            direct.then_some(local).into_iter().chain(
                aliases
                    .get(local)
                    .into_iter()
                    .flatten()
                    .map(|name| name.as_ref()),
            )
        };
        if let Declaration::VariableDeclaration(vars) = declaration {
            for binding in &vars.declarations {
                let BindingPattern::BindingIdentifier(id) = &binding.id else {
                    continue;
                };
                let Some(Expression::CallExpression(call)) =
                    binding.init.as_ref().map(Expression::get_inner_expression)
                else {
                    continue;
                };
                let local = id.name.as_str();
                found.extend(names(local).map(|name| Candidate {
                    local,
                    export: name.to_string(),
                    method: None,
                    source: Source::Factory(call.callee.get_inner_expression()),
                    field: None,
                }));
            }
            continue;
        }
        let local = match declaration {
            Declaration::FunctionDeclaration(f) => f.id.as_ref(),
            Declaration::ClassDeclaration(c) => c.id.as_ref(),
            _ => None,
        };
        let Some(local) = local.map(|id| id.name.as_str()) else {
            continue;
        };
        let names = names(local);
        if names.clone().next().is_none() {
            continue;
        }
        match declaration {
            Declaration::FunctionDeclaration(function) => {
                let count = count_visits(function);
                if count > 0 {
                    found.extend(names.clone().map(|name| Candidate {
                        local,
                        export: name.to_string(),
                        method: None,
                        source: Source::Function(function, count),
                        field: None,
                    }));
                }
            }
            Declaration::ClassDeclaration(class) => {
                for item in &class.body.body {
                    let ClassElement::MethodDefinition(method) = item else {
                        continue;
                    };
                    if method.r#static || method.kind != MethodDefinitionKind::Method {
                        continue;
                    }
                    let PropertyKey::StaticIdentifier(key) = &method.key else {
                        continue;
                    };
                    let count = count_visits(&method.value);
                    if count > 0 {
                        found.extend(names.clone().map(|name| Candidate {
                            local,
                            export: name.to_string(),
                            method: Some(key.name.to_string()),
                            source: Source::Function(&method.value, count),
                            field: super::super::classes::page_field(class, key.name.as_str()),
                        }));
                    }
                }
            }
            _ => {}
        }
    }
    found
}
