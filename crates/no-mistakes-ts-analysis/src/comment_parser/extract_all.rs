/// Extract all line, `/* ... */` block, and `<!-- ... -->` HTML comment bodies
/// from one line while tracking strings, regexes, templates, and multi-line comments.
///
/// Lexical line scanning is required here because `ast-grep-ignore-freshness`
/// inspects arbitrary user-selected repository globs across multiple host
/// languages where no single parser crate covers all extensions uniformly (Markdown
/// and Rust route to `pulldown_cmark` and `ra_ap_rustc_lexer` in `host_comments`).
pub fn line_comment_and_block_bodies<'a>(
    line: &'a str,
    state: &mut LineCommentScanState,
) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut escaped = false;
    let mut in_regex = false;
    let mut in_regex_char_class = false;
    let mut in_unquoted_url = false;
    let mut prev_significant = None;
    let mut block_start = state.in_block_comment.then_some(0usize);
    let mut html_start = state.in_html_comment.then_some(0usize);
    let mut chars = line.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if state.in_block_comment {
            if ch == '*' && chars.peek().is_some_and(|(_, next)| *next == '/') {
                out.push(&line[block_start.unwrap_or(0)..idx]);
                chars.next();
                state.in_block_comment = false;
                block_start = None;
            }
            continue;
        }
        if state.in_html_comment {
            if line[idx..].starts_with("-->") {
                out.push(&line[html_start.unwrap_or(0)..idx]);
                let stop = idx + 3;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
                state.in_html_comment = false;
                html_start = None;
            }
            continue;
        }
        if consume_raw_html_tag(line, idx, ch, &mut chars, state) {
            continue;
        }
        if consume_unquoted_url(ch, &mut in_unquoted_url)
            || consume_regex(
                ch,
                &mut escaped,
                &mut in_regex,
                &mut in_regex_char_class,
                &mut prev_significant,
            )
            || consume_quote(ch, &mut chars, &mut escaped, state, &mut prev_significant)
        {
            continue;
        }
        if let Some(depth) = state.template_braces.last_mut() {
            if ch == '{' {
                *depth += 1;
            } else if ch == '}' {
                if *depth == 0 {
                    state.template_braces.pop();
                    state.quote = Some('`');
                } else {
                    *depth -= 1;
                }
                continue;
            }
        }
        if state.track_quotes && matches!(ch, '\'' | '"' | '`') {
            state.quote = Some(ch);
            continue;
        }
        let next = chars.peek().map(|(_, next)| *next);
        if ch == '/' && next == Some('*') && block_comment_can_start(line, idx) {
            state.in_block_comment = true;
            chars.next();
            block_start = Some(idx + 2);
            continue;
        }
        if ch == '<'
            && line[idx..].starts_with("<!--")
            && (state.html_comments_anywhere || comment_prefix_can_start(line, idx))
        {
            if let Some(end) = line[idx + 4..].find("-->") {
                out.push(&line[idx + 4..idx + 4 + end]);
                let stop = idx + 4 + end + 3;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
            } else {
                state.in_html_comment = true;
                html_start = Some(idx + 4);
                let stop = idx + 4;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
            }
            continue;
        }
        if ch == '/' && next == Some('/') {
            out.push(&line[idx + 2..]);
            break;
        }
        if ch == '#' && (state.hash_comments_anywhere || comment_prefix_can_start(line, idx)) {
            out.push(&line[idx + 1..]);
            break;
        }
        if ch == '-' && next == Some('-') && dash_comment_can_start(line, idx) {
            out.push(&line[idx + 2..]);
            break;
        }
        if ch == '/' && regex_can_start_at(line, idx, prev_significant) {
            in_regex = true;
            continue;
        }
        if ch == ':'
            && line[idx + ch.len_utf8()..].starts_with("//")
            && has_url_scheme_before_colon(line, idx)
        {
            in_unquoted_url = true;
            continue;
        }
        if !ch.is_whitespace() {
            prev_significant = Some(ch);
        }
    }
    if state.in_block_comment {
        out.push(&line[block_start.unwrap_or(0)..]);
    }
    if state.in_html_comment {
        out.push(&line[html_start.unwrap_or(0)..]);
    }
    out
}

const RAW_HTML_TAGS: &[&str] = &["textarea", "title", "script", "style", "xmp"];

fn match_tag_gt(rest: &str, tag: &str) -> Option<(usize, bool)> {
    let name = rest.get(..tag.len())?;
    if !name.eq_ignore_ascii_case(tag) {
        return None;
    }
    let after = &rest[tag.len()..];
    let boundary = after
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_whitespace() || matches!(*b, b'>' | b'/'));
    let gt = boundary.then(|| after.find('>')).flatten()?;
    Some((tag.len() + gt + 1, !after[..gt].trim_end().ends_with('/')))
}

fn consume_raw_html_tag(
    line: &str,
    idx: usize,
    ch: char,
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    state: &mut LineCommentScanState,
) -> bool {
    if let Some(tag) = state.raw_html_tag {
        if ch == '<' && line[idx + 1..].starts_with('/') {
            if let Some((advance, _)) = match_tag_gt(&line[idx + 2..], tag) {
                let stop = idx + 2 + advance;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
                state.raw_html_tag = None;
            }
        }
        return true;
    }
    if !state.html_comments_anywhere || ch != '<' || line[idx..].starts_with("<!--") {
        return false;
    }
    for &tag in RAW_HTML_TAGS {
        if let Some((advance, opens_raw)) = match_tag_gt(&line[idx + 1..], tag) {
            if opens_raw {
                state.raw_html_tag = Some(tag);
            }
            let stop = idx + 1 + advance;
            while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                chars.next();
            }
            return true;
        }
    }
    false
}
