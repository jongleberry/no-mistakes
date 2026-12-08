const RAW_HTML_TAGS: &[&str] = &["textarea", "title", "script", "style", "xmp"];
const XML_CDATA_SENTINEL: &str = "![CDATA[";

enum RawTagMatch {
    Complete(usize, bool),
    Incomplete(bool),
}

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
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    state: &mut LineCommentScanState,
) -> bool {
    if let Some((tag, is_closing, mut prev_slash)) = state.pending_raw_tag {
        if ch == '>' {
            if is_closing {
                state.raw_html_tag = None;
            } else if !prev_slash {
                state.raw_html_tag = Some(tag);
            }
            state.pending_raw_tag = None;
        } else if !ch.is_whitespace() {
            prev_slash = ch == '/';
            state.pending_raw_tag = Some((tag, is_closing, prev_slash));
        }
        return true;
    }
    if let Some(tag) = state.raw_html_tag {
        if tag == XML_CDATA_SENTINEL {
            if line[idx..].starts_with("]]>") {
                let stop = idx + 3;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
                state.raw_html_tag = None;
            }
            return true;
        }
        if ch == '<' && line[idx + 1..].starts_with('/') {
            match match_raw_tag(&line[idx + 2..], tag) {
                Some(RawTagMatch::Complete(advance, _)) => {
                    let stop = idx + 2 + advance;
                    while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                        chars.next();
                    }
                    state.raw_html_tag = None;
                }
                Some(RawTagMatch::Incomplete(prev_slash)) => {
                    state.pending_raw_tag = Some((tag, true, prev_slash));
                    while chars.next().is_some() {}
                }
                None => {}
            }
        }
        return true;
    }
    if state.xml_markup && state.quote.is_none() && line[idx..].starts_with("<![CDATA[") {
        state.raw_html_tag = Some(XML_CDATA_SENTINEL);
        let stop = idx + 9;
        while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
            chars.next();
        }
        return true;
    }
    if !state.html_comments_anywhere
        || state.xml_markup
        || state.quote.is_some()
        || ch != '<'
        || line[idx..].starts_with("<!--")
    {
        return false;
    }
    for &tag in RAW_HTML_TAGS {
        match match_raw_tag(&line[idx + 1..], tag) {
            Some(RawTagMatch::Complete(advance, opens_raw)) => {
                if opens_raw {
                    state.raw_html_tag = Some(tag);
                }
                let stop = idx + 1 + advance;
                while chars.peek().is_some_and(|(pos, _)| *pos < stop) {
                    chars.next();
                }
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
