use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::runner::Runner;

#[derive(Clone, Copy)]
pub struct SelectedRunners {
    pub vitest: bool,
    pub jest: bool,
}

impl SelectedRunners {
    pub fn includes_all(self) -> bool {
        self.jest
    }

    pub fn includes_vitest(self) -> bool {
        self.vitest
    }

    pub fn includes(self, runner: Runner) -> bool {
        match runner {
            Runner::Vitest => self.vitest,
            Runner::Jest => self.jest,
            Runner::Playwright => true,
        }
    }

    pub fn for_config(config: &NoMistakesConfig) -> Self {
        let rules = config.rule_applications(super::super::RULE_ID);
        let all = all_runner_projects(config);
        Self {
            vitest: all || rules.iter().any(|rule| !rule.tests.vitest.is_empty()),
            jest: all,
        }
    }
}

pub fn all_runner_projects(config: &NoMistakesConfig) -> bool {
    let rules = config.rule_applications(super::super::RULE_ID);
    rules.is_empty()
        || rules
            .iter()
            .any(|rule| rule_selects_all_runners(config, rule))
}

pub fn rule_selects_all_runners(config: &NoMistakesConfig, rule: &RuleDef) -> bool {
    // Application scope narrows an explicit runner selection; it does not turn
    // that selection into a broad Vitest/Jest execution.
    rule.tests.bun.is_empty()
        && rule.tests.vitest.is_empty()
        && rule.tests.playwright.is_empty()
        && (rule.applies_to_repository()
            || rule
                .projects
                .iter()
                .any(|name| config.projects.contains_key(name)))
}
