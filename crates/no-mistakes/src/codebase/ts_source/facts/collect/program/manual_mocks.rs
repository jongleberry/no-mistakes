use crate::codebase::ts_source::module_facts;
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilderReturn;

pub(super) fn specifiers(
    program: &Program<'_>,
    mock_candidate: bool,
    semantic: Option<&SemanticBuilderReturn<'_>>,
    bindings: Option<&module_facts::TypeScriptModuleFacts>,
) -> Vec<(String, no_mistakes_ts_facts::extract::ImportKind)> {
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
    facts
        .module_mock_calls
        .iter()
        // A possible resource dependency does not prove a full mock boundary.
        .filter(|call| call.automock)
        .filter_map(|call| call.specifier.clone().map(|name| (name, call.import_kind)))
        .collect()
}
