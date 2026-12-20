use super::TestPlanFrameworkConfig;
use crate::config::v2::schema::NoMistakesConfig;

pub(crate) fn framework_plans(
    config: &NoMistakesConfig,
) -> [(&'static str, &TestPlanFrameworkConfig); 16] {
    [
        ("dotnet", &config.test_plan.dotnet),
        ("playwright", &config.test_plan.playwright),
        ("vitest", &config.test_plan.vitest),
        ("swift", &config.test_plan.swift),
        ("python", &config.test_plan.python),
        ("go", &config.test_plan.go),
        ("cargo", &config.test_plan.cargo),
        ("rails", &config.test_plan.rails),
        ("php", &config.test_plan.php),
        ("java", &config.test_plan.java),
        ("kotlin", &config.test_plan.kotlin),
        ("elixir", &config.test_plan.elixir),
        ("dart", &config.test_plan.dart),
        ("bun", &config.test_plan.bun),
        ("node", &config.test_plan.node),
        ("jest", &config.test_plan.jest),
    ]
}
