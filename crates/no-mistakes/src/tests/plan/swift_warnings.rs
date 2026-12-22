use super::Warning;
use crate::codebase::swift::SwiftFactMap;
use crate::codebase::ts_source::relative_slash_path;
use std::path::Path;

pub(crate) fn extend(warnings: &mut Vec<Warning>, root: &Path, facts: &SwiftFactMap) {
    for diag in &facts.xcode_diagnostics {
        warnings.push(Warning {
            r#type: "swift-xcode-incomplete".into(),
            file: relative_slash_path(root, &diag.path),
            line: None,
            message: format!("Incomplete Xcode project analysis. {}", diag.message),
        });
    }
}
