use super::Unanalyzable;

pub fn default_unanalyzable(rule: &str) -> Unanalyzable {
    if rule == crate::codebase::rules::NO_CROSS_PACKAGE_RELATIVE_IMPORTS
        || crate::codebase::rules::cross_module::RULES.contains(&rule)
    {
        Unanalyzable::Advise
    } else {
        Unanalyzable::Report
    }
}
