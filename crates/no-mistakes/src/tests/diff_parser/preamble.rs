use super::paths::parse_hunk_header;
use anyhow::Result;

pub(super) const MISSING_HEADER: &str = "unsupported diff format: expected a `diff --git` header";

pub(super) fn validate_preamble(preamble: &[&str]) -> Result<()> {
    if preamble.iter().all(|line| line.trim().is_empty()) {
        return Ok(());
    }
    let (tail, strict_headers) = match find_format_patch_separator(preamble) {
        Some(sep) => (&preamble[sep + 1..], true),
        None => (preamble, false),
    };
    if has_orphan_diff_section(tail, strict_headers) {
        anyhow::bail!(MISSING_HEADER);
    }
    Ok(())
}

pub(super) fn is_combined_diff_header(line: &str) -> bool {
    line.starts_with("diff --cc ") || line.starts_with("diff --combined ")
}

fn find_format_patch_separator(preamble: &[&str]) -> Option<usize> {
    let body_start = format_patch_body_start(preamble)?;
    (body_start..preamble.len()).rev().find(|&idx| {
        preamble[idx] == "---"
            && preamble[idx + 1..]
                .iter()
                .find(|line| !line.trim().is_empty())
                .is_some_and(|line| is_diffstat_line(line))
    })
}

fn format_patch_body_start(preamble: &[&str]) -> Option<usize> {
    let first_idx = preamble.iter().position(|line| !line.trim().is_empty())?;
    let first = preamble[first_idx];
    let starts_mbox = is_mbox_from_line(first);
    if !starts_mbox
        && !first.starts_with("From: ")
        && !first.starts_with("Subject: ")
        && !first.starts_with("Date: ")
    {
        return None;
    }
    let mut saw_mail_header = first.starts_with("From: ") || first.starts_with("Subject: ");
    for (idx, &line) in preamble.iter().enumerate().skip(first_idx + 1) {
        if line.trim().is_empty() || line == "---" {
            return (starts_mbox || saw_mail_header).then_some(idx);
        }
        saw_mail_header |= line.starts_with("From: ") || line.starts_with("Subject: ");
    }
    None
}

fn is_diffstat_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(' ') else {
        return false;
    };
    if let Some((_, stat)) = rest.split_once(" | ") {
        let stat = stat.trim_start();
        return stat.starts_with("Bin ") || stat.as_bytes().first().is_some_and(u8::is_ascii_digit);
    }
    is_diffstat_summary_line(rest)
}

fn is_diffstat_summary_line(rest: &str) -> bool {
    const PREFIXES: [&str; 6] = [
        "create mode ",
        "delete mode ",
        "mode change ",
        "rename ",
        "copy ",
        "rewrite ",
    ];
    if PREFIXES.iter().any(|prefix| rest.starts_with(prefix)) {
        return true;
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0
        && (rest[digits..].starts_with(" file changed")
            || rest[digits..].starts_with(" files changed"))
}

fn is_mbox_from_line(line: &str) -> bool {
    line.strip_prefix("From ")
        .and_then(|rest| rest.split_whitespace().next())
        .is_some_and(|sha| sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn has_orphan_diff_section(lines: &[&str], strict_headers: bool) -> bool {
    let first_non_empty = lines.iter().position(|line| !line.trim().is_empty());
    let mut prev_old_path = false;
    for (idx, &line) in lines.iter().enumerate() {
        if prev_old_path
            && line.starts_with("+++ ")
            && (strict_headers || first_non_empty == Some(idx - 1))
        {
            return true;
        }
        if is_orphan_hunk_at(lines, idx, strict_headers || first_non_empty == Some(idx))
            || is_orphan_git_header(line)
        {
            return true;
        }
        prev_old_path = line.starts_with("--- ");
    }
    false
}

fn is_orphan_hunk_at(lines: &[&str], idx: usize, allow_bare: bool) -> bool {
    let line = lines[idx];
    let is_hunk = (line.starts_with("@@ ") && parse_hunk_header(line).is_some())
        || is_combined_hunk_header(line);
    is_hunk
        && (allow_bare
            || lines
                .get(idx + 1)
                .is_some_and(|next| is_hunk_body_line(next)))
}

fn is_hunk_body_line(line: &str) -> bool {
    line.starts_with([' ', '+', '-']) && !line.starts_with("--- ") && !line.starts_with("+++ ")
}

fn is_combined_hunk_header(line: &str) -> bool {
    let mut parts = line.split_whitespace();
    let Some(open) = parts
        .next()
        .filter(|tok| tok.len() >= 3 && tok.bytes().all(|b| b == b'@'))
    else {
        return false;
    };
    if !line.starts_with(open) {
        return false;
    }
    let (mut saw_minus, mut saw_plus) = (false, false);
    for token in parts {
        if token == open {
            return saw_minus && saw_plus;
        }
        saw_minus |= token.starts_with('-');
        saw_plus |= token.starts_with('+');
    }
    false
}

fn is_orphan_git_header(line: &str) -> bool {
    is_combined_diff_header(line)
        || is_git_index_header(line)
        || is_git_mode_header(line)
        || line.starts_with("rename from ")
        || line.starts_with("copy from ")
        || line.starts_with("GIT binary patch")
        || (line.starts_with("Binary files ") && line.ends_with(" differ"))
}

fn is_git_index_header(line: &str) -> bool {
    line.strip_prefix("index ")
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|range| range.split_once(".."))
        .is_some_and(|(left, right)| {
            !left.is_empty()
                && !right.is_empty()
                && left
                    .split(',')
                    .all(|sha| !sha.is_empty() && sha.bytes().all(|b| b.is_ascii_hexdigit()))
                && right.bytes().all(|b| b.is_ascii_hexdigit())
        })
}

fn is_git_mode_header(line: &str) -> bool {
    const PREFIXES: [&str; 4] = [
        "new file mode ",
        "deleted file mode ",
        "old mode ",
        "new mode ",
    ];
    PREFIXES.iter().any(|prefix| {
        line.strip_prefix(prefix)
            .is_some_and(|mode| !mode.is_empty() && mode.bytes().all(|b| matches!(b, b'0'..=b'7')))
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "preamble/tests.rs"]
mod tests;
