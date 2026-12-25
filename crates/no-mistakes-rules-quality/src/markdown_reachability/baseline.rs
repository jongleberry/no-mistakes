use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct BaselineEntry {
    pub(super) state: String,
    #[serde(default)]
    pub(super) depth: Option<usize>,
}

impl BaselineEntry {
    pub(super) fn depth(depth: usize) -> Self {
        Self {
            state: "depth".to_string(),
            depth: Some(depth),
        }
    }

    pub(super) fn describe(&self) -> String {
        match self.depth {
            Some(depth) => format!("{} {depth}", self.state),
            None => self.state.clone(),
        }
    }

    pub(super) fn unreachable() -> Self {
        Self {
            state: "unreachable".to_string(),
            depth: None,
        }
    }
}
