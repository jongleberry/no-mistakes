use super::Options;
use std::collections::HashMap;
use std::path::PathBuf;

pub(super) fn dependabot_scan_path(opts: &Options, by_rel: &HashMap<String, &PathBuf>) -> String {
    if let Some(path) = opts.dependabot_path.as_deref() {
        return path.to_string();
    }
    if by_rel.contains_key(".github/dependabot.yml") {
        ".github/dependabot.yml".to_string()
    } else {
        ".github/dependabot.yaml".to_string()
    }
}
