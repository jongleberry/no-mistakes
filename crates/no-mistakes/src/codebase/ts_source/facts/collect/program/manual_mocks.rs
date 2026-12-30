use crate::codebase::ts_source::module_facts;
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilderReturn;

pub(super) fn specifiers(
    program: &Program<'_>,
    mock_candidate: bool,
    semantic: Option<&SemanticBuilderReturn<'_>>,
    bindings: Option<&module_facts::TypeScriptModuleFacts>,
) -> Vec<no_mistakes_ts_facts::module_facts::ManualMock> {
    if !mock_candidate {
        return Vec::new();
    }
    let extracted;
    let facts = match bindings {
        Some(facts) => facts,
        None => {
            extracted = match semantic {
                Some(built) => {
                    module_facts::extract_from_semantic(&built.semantic, &built.diagnostics, false)
                }
                None => module_facts::extract_with_arguments(program, false),
            };
            &extracted
        }
    };
    facts.manual_mocks.clone()
}

/// Preserve evidence that a runner reached a wrapper, without assuming the
/// wrapper returns its argument. Only module-level value imports can qualify.
pub(super) fn forwards(
    program: &Program<'_>,
    facts: &crate::codebase::dependencies::extract::ImportFacts,
    resources: bool,
) -> Vec<module_facts::ManualForward> {
    use oxc_ast::ast::{Declaration, Expression, Statement};
    if !resources || facts.imported_bindings.is_empty() || facts.exported_bindings.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for statement in &program.body {
        let vars = match statement {
            Statement::VariableDeclaration(vars) => vars,
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(vars) = &export.declaration else {
                    continue;
                };
                vars
            }
            _ => continue,
        };
        if !vars.kind.is_const() {
            continue;
        }
        for decl in &vars.declarations {
            let Some(local) = decl.id.get_binding_identifier() else {
                continue;
            };
            let (input, wrapped) = match decl.init.as_ref().map(Expression::get_inner_expression) {
                Some(Expression::Identifier(id)) => (id, false),
                Some(Expression::CallExpression(call)) => {
                    let [arg] = call.arguments.as_slice() else {
                        continue;
                    };
                    let Some(Expression::Identifier(id)) =
                        arg.as_expression().map(Expression::get_inner_expression)
                    else {
                        continue;
                    };
                    (id, true)
                }
                _ => continue,
            };
            if facts
                .imported_bindings
                .iter()
                .any(|i| !i.is_type_only && i.local == input.name.as_str())
            {
                result.push(module_facts::ManualForward {
                    local: local.name.to_string(),
                    input: input.name.to_string(),
                    wrapped,
                });
            }
        }
    }
    result
}
