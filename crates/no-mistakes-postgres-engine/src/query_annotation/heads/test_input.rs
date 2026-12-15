use super::HeadInput;
use std::sync::Arc;
pub(super) fn prepared(program: &oxc_ast::ast::Program<'_>) -> HeadInput {
    HeadInput {
        module_bindings: Some(Arc::new(
            no_mistakes_ts_facts::module_facts::extract_with_arguments(program, false),
        )),
        parse_error: None,
        operational_error: None,
        fatal_parse_error: false,
    }
}
