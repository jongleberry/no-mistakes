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
    pub edges: Vec<Edge>,
    pub possible_edges: Vec<Edge>,
    pub helper_references: Vec<SelectorHelperReferenceWithValue>,
    pub browser_setting_warnings: Vec<BrowserSettingWarning>,
}

// Evidence that an unreadable `baseURL`/`testIdAttribute` matters for one
// test file: an absolute URL that matched nothing, or a `getByTestId` use
// with no readable attribute. `usage` is the URL or selector text.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BrowserSettingWarning {
    pub key: &'static str,
    pub config_file: std::path::PathBuf,
    pub config_line: u32,
    pub test_file: Arc<String>,
    pub test_line: u32,
    pub usage: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SelectorHelperReferenceWithValue {
    pub attribute: String,
    pub value: String,
    pub reference: SelectorHelperReference,
}

// Emit one warning per unreadable reading, deduplicated by config file and
// line across the test file's occurrences.
pub fn push_browser_setting_warnings(
    warnings: &mut Vec<BrowserSettingWarning>,
    warned: &mut std::collections::BTreeSet<(std::path::PathBuf, u32)>,
    readings: &[crate::playwright_config::UnreadableBrowserSetting],
    key: &'static str,
    test_file: &Arc<String>,
    test_line: u32,
    usage: &str,
) {
    for reading in readings {
        if warned.insert((reading.file.clone(), reading.line)) {
            warnings.push(BrowserSettingWarning {
                key,
                config_file: reading.file.clone(),
                config_line: reading.line,
                test_file: test_file.clone(),
                test_line,
                usage: usage.to_owned(),
            });
        }
    }
}
