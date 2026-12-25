#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TestPlanLimit {
    pub percent: Option<TestPlanPercent>,
    pub files: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum TestPlanPercent {
    Number(f64),
    String(String),
}

no_mistakes_rule_kernel::option_shapes!(TestPlanPercent, "a number or a string such as `50%`", number => Number, string => String);

impl TestPlanPercent {
    pub fn value(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::String(raw) => {
                let trimmed = raw.trim();
                trimmed.strip_suffix('%').unwrap_or(trimmed).parse().ok()
            }
        }
    }
}
