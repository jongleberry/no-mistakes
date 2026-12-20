#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TestPlanLimit {
    pub percent: Option<TestPlanPercent>,
    pub files: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum TestPlanPercent {
    Number(f64),
    String(String),
}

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
