const RAW_HTML_TAGS: &[&str] = &["textarea", "title", "script", "style", "xmp"];
const XML_CDATA_SENTINEL: &str = "![CDATA[";

enum RawTagMatch {
    Complete(usize, bool),
    Incomplete(bool),
}

type RawChars<'a, 'b> = &'b mut std::iter::Peekable<std::str::CharIndices<'a>>;

fn match_raw_tag(rest: &str, tag: &str) -> Option<RawTagMatch> {
    let name = rest.get(..tag.len())?;
    if !name.eq_ignore_ascii_case(tag) {
        return None;
    }
    let after = &rest[tag.len()..];
    let boundary = after.is_empty()
        || after.as_bytes()[0].is_ascii_whitespace()
        || matches!(after.as_bytes()[0], b'>' | b'/');
    if !boundary {
        return None;
    }
    if let Some(gt) = after.find('>') {
        Some(RawTagMatch::Complete(
            tag.len() + gt + 1,
            !after[..gt].trim_end().ends_with('/'),
        ))
    } else {
        Some(RawTagMatch::Incomplete(after.trim_end().ends_with('/')))
    }
}

pub(crate) fn consume_raw_html_tag(
    line: &str,
    idx: usize,
    ch: char,
    chars: RawChars<'_, '_>,
    state: &mut LineCommentScanState,
) -> bool {
    if let Some(pending) = state.pending_raw_tag {
        continue_pending_tag(ch, pending, state);
        return true;
    }
    if let Some(tag) = state.raw_html_tag {
        consume_inside_raw_html(line, idx, ch, tag, chars, state);
        return true;
    }
    if state.xml_markup && state.quote.is_none() && line[idx..].starts_with("<![CDATA[") {
        state.raw_html_tag = Some(XML_CDATA_SENTINEL);
        skip_until(chars, idx + 9);
        return true;
    }
    raw_html_tag_opens(line, idx, ch, state) && open_raw_html_tag(line, idx, chars, state)
}

fn continue_pending_tag(
    ch: char,
    (tag, is_closing, prev_slash): (&'static str, bool, bool),
    state: &mut LineCommentScanState,
) {
    if ch == '>' {
        if is_closing {
            state.raw_html_tag = None;
        } else if !prev_slash {
            state.raw_html_tag = Some(tag);
        }
        state.pending_raw_tag = None;
    } else if !ch.is_whitespace() {
        state.pending_raw_tag = Some((tag, is_closing, ch == '/'));
    }
}

fn consume_inside_raw_html(
    line: &str,
    idx: usize,
    ch: char,
    tag: &'static str,
    chars: RawChars<'_, '_>,
    state: &mut LineCommentScanState,
) {
    if tag == XML_CDATA_SENTINEL {
        if line[idx..].starts_with("]]>") {
            skip_until(chars, idx + 3);
            state.raw_html_tag = None;
        }
        return;
    }
    if ch != '<' || !line[idx + 1..].starts_with('/') {
        return;
    }
    match match_raw_tag(&line[idx + 2..], tag) {
        Some(RawTagMatch::Complete(advance, _)) => {
            skip_until(chars, idx + 2 + advance);
            state.raw_html_tag = None;
        }
        Some(RawTagMatch::Incomplete(prev_slash)) => {
            state.pending_raw_tag = Some((tag, true, prev_slash));
            while chars.next().is_some() {}
        }
        None => {}
    }
}

fn raw_html_tag_opens(line: &str, idx: usize, ch: char, state: &LineCommentScanState) -> bool {
    state.html_comments_anywhere
        && !state.xml_markup
        && state.quote.is_none()
        && ch == '<'
        && !line[idx..].starts_with("<!--")
}

fn open_raw_html_tag(
    line: &str,
    idx: usize,
    chars: RawChars<'_, '_>,
    state: &mut LineCommentScanState,
) -> bool {
    for &tag in RAW_HTML_TAGS {
        match match_raw_tag(&line[idx + 1..], tag) {
            Some(RawTagMatch::Complete(advance, opens_raw)) => {
                if opens_raw {
                    state.raw_html_tag = Some(tag);
                }
                skip_until(chars, idx + 1 + advance);
                return true;
            }
            Some(RawTagMatch::Incomplete(prev_slash)) => {
                state.pending_raw_tag = Some((tag, false, prev_slash));
                while chars.next().is_some() {}
                return true;
            }
            None => {}
        }
    }
    false
}
