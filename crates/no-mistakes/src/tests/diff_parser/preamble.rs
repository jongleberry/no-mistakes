use super::paths::parse_hunk_header;
use anyhow::Result;

pub(super) const MISSING_HEADER: &str = "unsupported diff format: expected a `diff --git` header";

pub(super) fn validate_preamble(preamble: &[&str]) -> Result<()> {
    if preamble.iter().all(|line| line.trim().is_empty()) {
        return Ok(());
    }
    let (tail, strict_headers) = if is_format_patch_header_block(preamble) {
        if let Some(sep) = preamble.iter().rposition(|&line| line == "---") {
            (&preamble[sep + 1..], true)
        } else {
            (preamble, false)
        }
    } else {
        (preamble, false)
    };
    if has_orphan_diff_section(tail, strict_headers) {
        anyhow::bail!(MISSING_HEADER);
    }
    Ok(())
}

fn is_format_patch_header_block(preamble: &[&str]) -> bool {
    let mut lines = preamble.iter().copied().skip_while(|l| l.trim().is_empty());
    let Some(first) = lines.next() else {
        return false;
    };
    let starts_mbox = is_mbox_from_line(first);
    if !starts_mbox
        && !first.starts_with("From: ")
        && !first.starts_with("Subject: ")
        && !first.starts_with("Date: ")
    {
        return false;
    }
    let mut saw_mail_header = first.starts_with("From: ") || first.starts_with("Subject: ");
    for line in lines {
        if line.trim().is_empty() {
            break;
        }
        saw_mail_header |= line.starts_with("From: ") || line.starts_with("Subject: ");
    }
    starts_mbox || saw_mail_header
}

fn is_mbox_from_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("From ") else {
        return false;
    };
    let Some(sha) = rest.split_whitespace().next() else {
        return false;
    };
    sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit())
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
        if is_orphan_hunk_or_git_header(line) {
            return true;
        }
        prev_old_path = line.starts_with("--- ");
    }
    false
}

fn is_orphan_hunk_or_git_header(line: &str) -> bool {
    (line.starts_with("@@ ") && parse_hunk_header(line).is_some())
        || is_git_index_header(line)
        || is_git_mode_header(line)
        || line.starts_with("rename from ")
        || line.starts_with("copy from ")
        || line.starts_with("GIT binary patch")
        || (line.starts_with("Binary files ") && line.ends_with(" differ"))
}

fn is_git_index_header(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("index ") else {
        return false;
    };
    let Some(range) = rest.split_whitespace().next() else {
        return false;
    };
    let Some((left, right)) = range.split_once("..") else {
        return false;
    };
    !left.is_empty()
        && !right.is_empty()
        && left.bytes().all(|b| b.is_ascii_hexdigit())
        && right.bytes().all(|b| b.is_ascii_hexdigit())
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
