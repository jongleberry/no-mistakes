//! Merging coverage reports across duplicate `SF:` records and shards.

use crate::model::{CoverageReport, FileCoverage};

/// Merges `incoming` file coverage into `target` using saturating hit sums.
///
/// Function start/end lines preserve the first-seen definition while filling
/// missing metadata when an earlier record only saw `FNDA:` hits.
/// Indexed records merge by start line and alias. The largest known end line
/// survives so the range is independent of shard order. Legacy definitions
/// at an indexed start line become aliases of that group.
pub fn merge_file_coverage(target: &mut FileCoverage, incoming: &FileCoverage) {
    for (name, incoming_fn) in &incoming.functions {
        match target.functions.get_mut(name) {
            Some(existing) => {
                if existing.line.is_none() {
                    existing.line = incoming_fn.line;
                    existing.end_line = incoming_fn.end_line;
                } else if existing.end_line.is_none() && existing.line == incoming_fn.line {
                    existing.end_line = incoming_fn.end_line;
                }
                existing.hits = existing.hits.saturating_add(incoming_fn.hits);
            }
            None => {
                target.functions.insert(name.clone(), incoming_fn.clone());
            }
        }
    }

    for (&line, incoming_group) in &incoming.function_groups {
        let group = target.function_groups.entry(line).or_default();
        group.end_line = group.end_line.max(incoming_group.end_line);
        for (alias, &hits) in &incoming_group.aliases {
            group.add_alias_hits(alias, hits);
        }
    }

    if !target.function_groups.is_empty() {
        target.functions.retain(|name, function| {
            let line = function.line.or_else(|| {
                let mut matches = target
                    .function_groups
                    .iter()
                    .filter_map(|(&line, group)| group.aliases.contains_key(name).then_some(line));
                let line = matches.next()?;
                matches.next().is_none().then_some(line)
            });
            let Some(group) = line.and_then(|line| target.function_groups.get_mut(&line)) else {
                return true;
            };
            group.end_line = group.end_line.max(function.end_line);
            group.add_alias_hits(name, function.hits);
            false
        });
    }

    for (key, &hits) in &incoming.branches {
        let entry = target.branches.entry(key.clone()).or_insert(0);
        *entry = entry.saturating_add(hits);
    }

    for (&line, &hits) in &incoming.lines {
        let entry = target.lines.entry(line).or_insert(0);
        *entry = entry.saturating_add(hits);
    }
}

/// Merges `incoming` into `target` in place, ignoring test names (`TN:`).
pub fn merge_into(target: &mut CoverageReport, incoming: &CoverageReport) {
    for (file, cov) in &incoming.files {
        let dest = target.files.entry(file.clone()).or_default();
        merge_file_coverage(dest, cov);
    }
}

/// Merges multiple coverage reports into a new deterministic report.
pub fn merge_reports<'a, I>(reports: I) -> CoverageReport
where
    I: IntoIterator<Item = &'a CoverageReport>,
{
    let mut merged = CoverageReport::new();
    for report in reports {
        merge_into(&mut merged, report);
    }
    merged
}
