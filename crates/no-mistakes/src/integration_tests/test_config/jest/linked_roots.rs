use crate::integration_tests::runner_config::{
    cached_sources, record_linked_root, LinkedDiscoveryRoot,
};
use std::path::{Path, PathBuf};

/// Project Jest `roots` entries through tracked directory symlinks and rewrite
/// matching `testMatch` prefixes so Jest matches files under the real target,
/// mirroring Jest 30.5.2 (which follows links at or above `roots` only).
pub(super) fn project_effective_roots(
    config: &str,
    effective_root_dir: &Path,
    effective_roots: Vec<PathBuf>,
    test_match: Option<&mut Vec<String>>,
) -> Vec<PathBuf> {
    let Some(links) = cached_sources()
        .and_then(|s| s.plan_links.get().cloned())
        .filter(|l| !l.directory_links.is_empty())
    else {
        return effective_roots;
    };
    let mut mapped = Vec::new();
    let projected = effective_roots
        .into_iter()
        .map(|written_dir| {
            let mut followed = Vec::new();
            let Some(projected_dir) = links
                .project_walk(&written_dir, false, |link| followed.push(link.to_owned()))
                .pop()
            else {
                return written_dir;
            };
            record_linked_root(LinkedDiscoveryRoot {
                runner: "jest",
                config: config.to_string(),
                written_dir: written_dir.clone(),
                projected_dir: projected_dir.clone(),
                followed,
            });
            mapped.push((written_dir, projected_dir.clone()));
            projected_dir
        })
        .collect();
    if let Some(patterns) = test_match {
        for pattern in patterns.iter_mut() {
            let expanded = super::mapper::expand_root_dir_in_value(pattern, effective_root_dir);
            for (written_dir, projected_dir) in &mapped {
                let written = super::mapper::slash_path(written_dir);
                let projected = super::mapper::slash_path(projected_dir);
                if let Some(rest) = expanded.strip_prefix(&written) {
                    if rest.is_empty() || rest.starts_with('/') {
                        *pattern = format!("{projected}{rest}");
                        break;
                    }
                }
            }
        }
    }
    projected
}
