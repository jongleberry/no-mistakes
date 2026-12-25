use super::Unanalyzable;

pub fn default_unanalyzable(rule: &str) -> Unanalyzable {
    if rule == crate::codebase::rules::NO_CROSS_PACKAGE_RELATIVE_IMPORTS
        || rule == crate::codebase::rules::CONFIG_PATH_REFERENCES
        || crate::codebase::rules::cross_module::RULES.contains(&rule)
    {
        Unanalyzable::Advise
    } else {
        Unanalyzable::Report
    }
}
