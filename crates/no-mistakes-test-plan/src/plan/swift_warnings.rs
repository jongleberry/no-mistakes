use super::Warning;
use no_mistakes_core::codebase::swift::SwiftFactMap;
use no_mistakes_core::swift_api::collect_warnings;
use std::path::Path;

pub(crate) fn extend(warnings: &mut Vec<Warning>, root: &Path, facts: &SwiftFactMap) {
    let found = collect_warnings(root, facts).into_iter();
    warnings.extend(found.map(|warning| Warning {
        r#type: warning.r#type,
        file: warning.file,
        line: warning.line,
        message: warning.message,
    }));
}
