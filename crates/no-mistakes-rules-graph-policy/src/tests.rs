use super::RULES;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_graph_policy_for_tests(&RULES);
}
