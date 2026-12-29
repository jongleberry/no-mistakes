use super::RULES;
use no_mistakes_core::codebase::ts_source::facts::TsFactContext;
use std::path::PathBuf;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_graph_policy_for_tests(&RULES);
}

pub(crate) fn fact_context(root: PathBuf) -> TsFactContext {
    let mut context = TsFactContext::default();
    context.root = root;
    context
}
