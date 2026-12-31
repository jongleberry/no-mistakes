use super::Options;
use crate::integration_tests::runner_config::record_unresolved_vitest_projects;
use no_mistakes_rule_kernel::workspace_glob::VitestGlobSet;
use std::path::Path;

impl Options {
    /// Preserve readable entries and use the same uncertainty as a dynamic list.
    pub(in crate::integration_tests::test_config::vitest) fn validated(
        mut self,
        path: &Path,
    ) -> Self {
        let path = self.standalone_config_path.as_deref().unwrap_or(path);
        if matches!(self.discovery_dir, Some(Err(())))
            || (self.discovery_dir.is_some() && self.hidden_fields)
        {
            record_unresolved_vitest_projects(path, 1);
            self.unread_root = true;
        }
        let include_gap = retain_readable(&mut self.include);
        let exclude_gap = retain_readable(&mut self.exclude);
        if include_gap || exclude_gap {
            record_unresolved_vitest_projects(path, 1);
            self.include_gap.unread |= include_gap;
            self.unread_exclude |= exclude_gap;
        }
        for (key, unread) in [
            ("include", self.include_gap.unread && self.include.is_some()),
            ("exclude", self.unread_exclude),
        ] {
            if unread {
                crate::integration_tests::runner_config::record_vitest_pattern_gap(path, key);
            }
        }
        self
    }
}

fn retain_readable(patterns: &mut Option<Vec<String>>) -> bool {
    let Some(patterns) = patterns else {
        return false;
    };
    let count = patterns.len();
    // Keep syntax errors in ordinary globs on the strict discovery path.
    patterns.retain(|pattern| {
        !pattern.contains(['(', ')']) || VitestGlobSet::build(std::slice::from_ref(pattern)).is_ok()
    });
    patterns.len() != count
}
