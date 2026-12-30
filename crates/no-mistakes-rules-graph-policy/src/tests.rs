use super::RULES;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::facts::{TsFactContext, TsFileFacts};
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_graph_policy_for_tests(&RULES);
}

pub(crate) fn file_facts(ts: TsFileFacts) -> Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    facts.ts = Arc::new(ts);
    Arc::new(facts)
}

pub(crate) fn fact_context(root: PathBuf) -> TsFactContext {
    let mut context = TsFactContext::default();
    context.root = root;
    context
}
