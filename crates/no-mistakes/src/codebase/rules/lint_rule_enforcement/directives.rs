use super::super::forbidden_lint_suppressions::Suppression;
use super::config::StaticConfig;

pub(super) fn may_disable(config: &StaticConfig, comment: &Suppression, id: &str) -> bool {
    let eslint = config.uses_eslint_directives();
    let relevant = comment.directive.starts_with("eslint-")
        || (!eslint && comment.directive.starts_with("oxlint-"));
    if !relevant {
        return false;
    }
    let rules = if eslint {
        &comment.rules
    } else {
        &comment.oxlint_rules
    };
    let id = config.rule_identity(id);
    rules.is_empty()
        || rules.iter().any(|rule| {
            if eslint {
                return !valid_rule_id(rule) || rule == id;
            }
            let name = rule.rsplit('/').next().unwrap_or(rule);
            !valid_rule_id(rule) || name == id
        })
}

fn valid_rule_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_/@".contains(&byte))
}
