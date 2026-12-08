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
    let mut comment_start = 0usize;
    let mut chars = line.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if consume_open_comment(line, (idx, ch), &mut chars, state, comment_start, &mut out) {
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
            || consume_template_brace(state, ch)
        {
            continue;
        }
        if state.track_quotes && matches!(ch, '\'' | '"' | '`') {
            state.quote = Some(ch);
            continue;
        }
        let next = chars.peek().map(|(_, next)| *next);
        if ch == '/' && next == Some('*') && block_comment_can_start(line, idx) {
            state.in_block_comment = true;
            chars.next();
            comment_start = idx + 2;
            continue;
        }
        if html_comment_opens(line, idx, ch, state) {
            comment_start = open_html_comment(line, idx, &mut chars, state, &mut out);
            continue;
        }
        if let Some(body) = trailing_comment_body(line, idx, (ch, next), state) {
            out.push(body);
            break;
        }
        if starts_regex(line, idx, ch, prev_significant, state) {
            in_regex = true;
            continue;
        }
        if starts_unquoted_url(line, idx, ch) {
            in_unquoted_url = true;
            continue;
        }
        if !ch.is_whitespace() {
            prev_significant = Some(ch);
        }
    }
    if state.in_block_comment || state.in_html_comment {
        out.push(&line[comment_start..]);
    }
    out
}

fn skip_until(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>, stop: usize) {
    while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
        chars.next();
    }
}

fn consume_open_comment<'a>(
    line: &'a str,
    (idx, ch): (usize, char),
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    state: &mut LineCommentScanState,
    start: usize,
    out: &mut Vec<&'a str>,
) -> bool {
    if state.in_block_comment {
        if ch == '*' && chars.peek().is_some_and(|(_, next)| *next == '/') {
            out.push(&line[start..idx]);
            chars.next();
            state.in_block_comment = false;
        }
        return true;
    }
    if state.in_html_comment {
        if line[idx..].starts_with("-->") {
            out.push(&line[start..idx]);
            skip_until(chars, idx + 3);
            state.in_html_comment = false;
        }
        return true;
    }
    false
}

fn consume_template_brace(state: &mut LineCommentScanState, ch: char) -> bool {
    let Some(depth) = state.template_braces.last_mut() else {
        return false;
    };
    match (ch, *depth) {
        ('{', _) => *depth += 1,
        ('}', 0) => {
            state.template_braces.pop();
            state.quote = Some('`');
            return true;
        }
        ('}', _) => {
            *depth -= 1;
            return true;
        }
        _ => {}
    }
    false
}

fn html_comment_opens(line: &str, idx: usize, ch: char, state: &LineCommentScanState) -> bool {
    ch == '<'
        && line[idx..].starts_with("<!--")
        && (state.html_comments_anywhere || comment_prefix_can_start(line, idx))
}

fn open_html_comment<'a>(
    line: &'a str,
    idx: usize,
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    state: &mut LineCommentScanState,
    out: &mut Vec<&'a str>,
) -> usize {
    let body = idx + 4;
    if let Some(end) = line[body..].find("-->") {
        out.push(&line[body..body + end]);
        skip_until(chars, body + end + 3);
    } else {
        state.in_html_comment = true;
        skip_until(chars, body);
    }
    body
}

fn trailing_comment_body<'a>(
    line: &'a str,
    idx: usize,
    (ch, next): (char, Option<char>),
    state: &LineCommentScanState,
) -> Option<&'a str> {
    if ch == '/' && next == Some('/') {
        return Some(&line[idx + 2..]);
    }
    if ch == '#' && (state.hash_comments_anywhere || comment_prefix_can_start(line, idx)) {
        return Some(&line[idx + 1..]);
    }
    (ch == '-' && next == Some('-') && dash_comment_can_start(line, idx))
        .then(|| &line[idx + 2..])
}

fn starts_regex(
    line: &str,
    idx: usize,
    ch: char,
    prev_significant: Option<char>,
    state: &LineCommentScanState,
) -> bool {
    ch == '/'
        && !(state.html_comments_anywhere && prev_significant == Some('<'))
        && regex_can_start_at(line, idx, prev_significant)
}

fn starts_unquoted_url(line: &str, idx: usize, ch: char) -> bool {
    ch == ':'
        && line[idx + ch.len_utf8()..].starts_with("//")
        && has_url_scheme_before_colon(line, idx)
}
