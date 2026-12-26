use super::Candidate;
use oxc_ast::ast::{
    ClassElement, Declaration, Expression, Function, MethodDefinitionKind, Program, PropertyKey,
    Statement,
};
#[derive(Default)]
struct Navigation(usize);

impl<'a> oxc_ast_visit::Visit<'a> for Navigation {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if matches!(&call.callee, Expression::StaticMemberExpression(m) if m.property.name == "goto")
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

pub fn targets<'a>(program: &'a Program<'a>) -> Vec<Candidate<'a>> {
    let mut found = Vec::new();
    for statement in &program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        match &export.declaration {
            Declaration::FunctionDeclaration(function) => {
                let Some(name) = &function.id else { continue };
                let count = count_visits(function);
                if count > 0 {
                    found.push(Candidate {
                        export: name.name.to_string(),
                        method: None,
                        function,
                        count,
                        field: None,
                    });
                }
            }
            Declaration::ClassDeclaration(class) => {
                let Some(name) = &class.id else { continue };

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
                        found.push(Candidate {
                            export: name.name.to_string(),
                            method: Some(key.name.to_string()),
                            function: &method.value,
                            count,
                            field: super::super::classes::page_field(class, key.name.as_str()),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    found
}
