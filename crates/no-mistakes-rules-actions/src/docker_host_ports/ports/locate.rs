pub(super) fn spec_line(source: &str, job: &str, spec: &str, skip: usize) -> usize {
    let lines: Vec<&str> = source.lines().collect();
    let (start, end) = job_span(&lines, job).unwrap_or((0, lines.len()));
    lines[start..end]
        .iter()
        .enumerate()
        .filter(|(_, line)| contains_token(line, spec))
        .nth(skip)
        .map(|(offset, _)| start + offset + 1)
        .unwrap_or(start + 1)
}

/// `5432:5432` is not a match inside `15432:5432`. Suppression follows the line.
fn contains_token(line: &str, spec: &str) -> bool {
    let part =
        |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '.' | ':' | '-' | '[' | ']' | '/');
    line.match_indices(spec).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + spec.len()..].chars().next();
        !before.is_some_and(part) && !after.is_some_and(part)
    })
}

/// Lines belonging to one job, so a repeated spec is not taken from another job.
fn job_span(lines: &[&str], job: &str) -> Option<(usize, usize)> {
    let jobs_at = lines.iter().position(|line| {
        let trimmed = line.trim();
        trimmed == "jobs:" || trimmed.starts_with("jobs:")
    })?;
    let jobs_indent = indent(lines[jobs_at]);
    let child = lines.iter().skip(jobs_at + 1).find_map(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        let level = indent(line);
        (level > jobs_indent).then_some(level)
    })?;
    let mut start = None;
    for (index, line) in lines.iter().enumerate().skip(jobs_at + 1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let level = indent(line);
        if level < child {
            return start.map(|found| (found, index));
        }
        if level != child {
            continue;
        }
        // The next job key ends this job, so a repeated spec is not taken from it.
        if let Some(found) = start {
            return Some((found, index));
        }
        if key_is(trimmed, job) {
            start = Some(index);
        }
    }
    start.map(|found| (found, lines.len()))
}

fn key_is(trimmed: &str, job: &str) -> bool {
    trimmed
        .split_once(':')
        .is_some_and(|(key, _)| key.trim().trim_matches(['"', '\'']) == job)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}
