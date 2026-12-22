use super::{NoMistakesConfig, RuleDef};

#[doc(hidden)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleExecutionScope {
    pub(crate) rule_id: String,
    pub(crate) application_ordinals: Option<Vec<usize>>,
}

impl NoMistakesConfig {
    #[doc(hidden)]
    pub fn rule_application_entries<'a>(&'a self, rule_id: &str) -> Vec<(usize, &'a RuleDef)> {
        let applications: Vec<_> = self
            .rules
            .iter()
            .enumerate()
            .filter(move |(_, rule)| {
                rule.enabled && rule.rule == rule_id && self.rule_has_effective_target(rule)
            })
            .collect();
        let Some(scope) = &self.rule_execution_scope else {
            return applications;
        };
        if scope.rule_id != rule_id {
            return applications;
        }
        let Some(ordinals) = &scope.application_ordinals else {
            return applications;
        };
        applications
            .into_iter()
            .enumerate()
            .filter(|(index, _)| ordinals.contains(&(index + 1)))
            .map(|(_, rule)| rule)
            .collect()
    }

    #[doc(hidden)]
    pub fn scoped_for_rule_execution(
        &self,
        rule_id: &str,
        application_ordinals: Option<Vec<usize>>,
    ) -> Self {
        let effective_rows: Vec<_> = self
            .rules
            .iter()
            .enumerate()
            .filter(|(_, rule)| {
                rule.enabled && rule.rule == rule_id && self.rule_has_effective_target(rule)
            })
            .map(|(index, _)| index)
            .collect();
        let mut scoped = self.clone();
        if let Some(ordinals) = &application_ordinals {
            for ordinal in ordinals {
                if let Some(row) = ordinal
                    .checked_sub(1)
                    .and_then(|index| effective_rows.get(index))
                {
                    scoped.rules[*row]
                        .resolved_application_index
                        .get_or_insert(*ordinal);
                }
            }
        }
        scoped.rule_execution_scope = Some(RuleExecutionScope {
            rule_id: rule_id.into(),
            application_ordinals,
        });
        scoped
    }

    #[doc(hidden)]
    pub fn rule_execution_selects(&self, rule_id: &str) -> bool {
        self.rule_execution_scope
            .as_ref()
            .is_none_or(|scope| scope.rule_id == rule_id)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "execution_scope_tests.rs"]
mod tests;
