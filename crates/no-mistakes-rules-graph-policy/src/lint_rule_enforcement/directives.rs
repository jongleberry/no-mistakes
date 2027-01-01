use super::super::forbidden_lint_suppressions::Suppression;
use super::config::{Shortfall, StaticConfig};
use super::{CheckFactMap, Path};

fn may_disable(config: &StaticConfig, comment: &Suppression, id: &str) -> bool {
    if config.biome() {
        let category = format!("lint/{id}");
        return comment.directive == "biome-ignore"
            && comment.rules.iter().any(|rule| {
                category == *rule
                    || category
                        .strip_prefix(rule)
                        .is_some_and(|tail| tail.starts_with('/'))
            });
    }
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

pub(super) fn shortfall(
    config: &StaticConfig,
    id: &str,
    path: &Path,
    facts: Option<&CheckFactMap>,
) -> Option<(usize, Shortfall)> {
    let Some(comments) = facts
        .and_then(|facts| facts.ts.get(path))
        .filter(|file| !file.ts.fatal_parse_error)
        .and_then(|file| file.lint_suppressions.as_deref())
        .and_then(|payload| payload.downcast_ref::<Vec<Suppression>>())
    else {
        return Some((
            1,
            Shortfall::Other("the file's lint directives could not be established"),
        ));
    };
    comments
        .iter()
        .find(|comment| may_disable(config, comment, id))
        .map(|comment| {
            (
                comment.line,
                Shortfall::Other("a lint directive may suppress or override the rule"),
            )
        })
}
