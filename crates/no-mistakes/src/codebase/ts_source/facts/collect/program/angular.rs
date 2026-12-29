use oxc_ast::ast::{
    Argument, CallExpression, Declaration, ExportDefaultDeclarationKind, Expression,
    ImportDeclarationSpecifier, ObjectPropertyKind, Program, Statement,
};

// Restrict lookup to module-level classes, where the imported local name
// cannot be shadowed by a function parameter or a nested declaration.
pub(super) fn apply_resources(
    facts: &mut crate::codebase::ts_source::facts::TsFileFacts,
    program: &Program<'_>,
) {
    facts.angular_resources = resources(program, &mut facts.component_resource_gap);
}

pub(super) fn resources(program: &Program<'_>, error: &mut Option<String>) -> Vec<String> {
    let mut paths = Vec::new();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.source.value != "@angular/core" || import.import_kind.is_type() {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            let (name, namespace) = match spec {
                ImportDeclarationSpecifier::ImportSpecifier(s)
                    if !s.import_kind.is_type() && s.imported.name() == "Component" =>
                {
                    (s.local.name.as_str(), false)
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    (s.local.name.as_str(), true)
                }
                _ => continue,
            };
            for stmt in &program.body {
                let class = match stmt {
                    Statement::ClassDeclaration(c) => c,
                    Statement::ExportDeclaration(e) => {
                        let Declaration::ClassDeclaration(c) = &e.declaration else {
                            continue;
                        };
                        c
                    }
                    Statement::ExportDefaultDeclaration(e) => {
                        let ExportDefaultDeclarationKind::ClassDeclaration(c) = &e.declaration
                        else {
                            continue;
                        };
                        c
                    }
                    _ => continue,
                };
                for decorator in &class.decorators {
                    let Expression::CallExpression(call) = &decorator.expression else {
                        continue;
                    };
                    let bound = match &call.callee {
                        Expression::Identifier(id) => !namespace && id.name == name,
                        Expression::StaticMemberExpression(member) => {
                            namespace
                                && member.property.name == "Component"
                                && matches!(&member.object, Expression::Identifier(id) if id.name == name)
                        }
                        _ => false,
                    };
                    if bound {
                        metadata(call, &mut paths, error);
                    }
                }
            }
        }
    }
    paths
}

fn metadata(call: &CallExpression<'_>, paths: &mut Vec<String>, error: &mut Option<String>) {
    let Some(Argument::ObjectExpression(obj)) = call.arguments.first() else {
        incomplete(error);
        return;
    };
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            incomplete(error);
            continue;
        };
        let key = p.key.static_name();
        match key.as_ref().and_then(|k| k.as_str()) {
            None => incomplete(error),
            Some("templateUrl" | "styleUrl") => literal(&p.value, paths, error),
            Some("styleUrls") => {
                let Expression::ArrayExpression(array) = &p.value else {
                    incomplete(error);
                    continue;
                };
                for item in &array.elements {
                    if let Some(expr) = item.as_expression() {
                        literal(expr, paths, error);
                    } else {
                        incomplete(error);
                    }
                }
            }
            _ => {}
        }
    }
}

fn literal(expr: &Expression<'_>, paths: &mut Vec<String>, error: &mut Option<String>) {
    let value = match expr.get_inner_expression() {
        Expression::StringLiteral(s) => Some(s.value),
        Expression::TemplateLiteral(t) => t.single_quasi(),
        _ => None,
    };
    if let Some(path) = value.as_ref().and_then(|v| v.as_str()).filter(|p| {
        !p.is_empty()
            && !p.starts_with('/')
            && !p.starts_with('\\')
            && !p.starts_with('~')
            && !p.contains(':')
    }) {
        paths.push(path.to_owned());
        return;
    }
    incomplete(error);
}

fn incomplete(error: &mut Option<String>) {
    error.get_or_insert_with(|| {
        "Angular resource requires builder resolution or nonliteral metadata".into()
    });
}
