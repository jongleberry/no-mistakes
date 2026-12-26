use super::browser_setting_warnings::BrowserSettingUse;
use crate::analysis::types::Edge;
use serde::Serialize;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorHelperReference {
    pub test_file: Arc<String>,
    pub line: u32,
    pub call: String,
}

#[derive(Default)]
pub struct TestFileAnalysis {
    pub uncertain_next_visit: bool,
    pub edges: Vec<Edge>,
    pub possible_edges: Vec<Edge>,
    pub helper_references: Vec<SelectorHelperReferenceWithValue>,
    pub browser_setting_uses: Vec<BrowserSettingUse>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SelectorHelperReferenceWithValue {
    pub attribute: String,
    pub value: String,
    pub reference: SelectorHelperReference,
}
