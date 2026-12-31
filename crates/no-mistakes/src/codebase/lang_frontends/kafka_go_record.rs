use super::kafka_go_imports::GoKafkaImports;

pub(super) struct GoTopicSpans {
    pub(super) produces: Vec<(usize, usize)>,
    pub(super) consumes: Vec<(usize, usize)>,
}

/// `Topic` fields at brace depth 1 inside supported Go Kafka producer/consumer records.
pub(super) fn go_outer_topic_spans(source: &str, imports: &GoKafkaImports<'_>) -> GoTopicSpans {
    let mut produces = Vec::new();
    let mut consumes = Vec::new();
    let mut i = 0;
    while i < source.len() {
        let ch = source[i..].chars().next().unwrap();
        if ch == '"' || ch == '\'' || ch == '`' {
            i += ch.len_utf8();
            skip_go_string(source, &mut i, ch);
            continue;
        }
        if let Some((brace, is_consume)) = go_record_brace(source, i, imports) {
            i = brace + 1;
            let target = if is_consume {
                &mut consumes
            } else {
                &mut produces
            };
            collect_depth_one_topics(source, &mut i, target);
            continue;
        }
        i += ch.len_utf8();
    }
    GoTopicSpans { produces, consumes }
}

fn go_record_brace(source: &str, i: usize, imports: &GoKafkaImports<'_>) -> Option<(usize, bool)> {
    if !ident_start(source, i) {
        return None;
    }
    let rest = &source[i..];
    let (name_len, is_consume) = if rest.starts_with("ProducerMessage") {
        ("ProducerMessage".len(), false)
    } else if imports.has_kafka_go && rest.starts_with("WriterConfig") {
        ("WriterConfig".len(), false)
    } else if rest.starts_with("Writer") {
        ("Writer".len(), false)
    } else if imports.has_kafka_go && rest.starts_with("ReaderConfig") {
        ("ReaderConfig".len(), true)
    } else if let Some(len) = aliased_type_len(rest, &imports.kafka_go_aliases, ".Message") {
        (len, false)
    } else if let Some(len) = aliased_type_len(rest, &imports.kgo_aliases, ".Record") {
        (len, false)
    } else {
        return None;
    };
    let after_name = &rest[name_len..];
    let trimmed = after_name.trim_start();
    if !trimmed.starts_with('{') {
        return None;
    }
    Some((
        i + name_len + (after_name.len() - trimmed.len()),
        is_consume,
    ))
}

fn aliased_type_len(rest: &str, aliases: &[&str], suffix: &str) -> Option<usize> {
    for alias in aliases {
        if let Some(after_alias) = rest.strip_prefix(alias) {
            if after_alias.starts_with(suffix) {
                return Some(alias.len() + suffix.len());
            }
        }
    }
    None
}

fn collect_depth_one_topics(source: &str, i: &mut usize, spans: &mut Vec<(usize, usize)>) {
    let mut depth = 1u32;
    while *i < source.len() && depth > 0 {
        let ch = source[*i..].chars().next().unwrap();
        let len = ch.len_utf8();
        if ch == '"' || ch == '\'' || ch == '`' {
            *i += len;
            skip_go_string(source, i, ch);
            continue;
        }
        if ch == '{' {
            depth += 1;
            *i += len;
            continue;
        }
        if ch == '}' {
            depth -= 1;
            *i += len;
            continue;
        }
        if depth == 1 {
            if let Some((start, end, next)) = topic_literal_span(source, *i) {
                spans.push((start, end));
                *i = next;
                continue;
            }
        }
        *i += len;
    }
}

fn topic_literal_span(source: &str, i: usize) -> Option<(usize, usize, usize)> {
    let rest = &source[i..];
    if !rest.starts_with("Topic") || !topic_boundary(source, i) {
        return None;
    }
    let mut cursor = i + "Topic".len();
    cursor = skip_ws(source, cursor);
    if !source[cursor..].starts_with(':') {
        return None;
    }
    cursor = skip_ws(source, cursor + 1);
    let quote = source[cursor..].chars().next()?;
    if !matches!(quote, '"' | '\'' | '`') {
        return None;
    }
    cursor += quote.len_utf8();
    let body = &source[cursor..];
    let close = body.find(quote)?;
    let text = &body[..close];
    if text.is_empty() || text.contains(['\n', '\r']) {
        return None;
    }
    let end = cursor + close;
    let next = end + quote.len_utf8();
    if quote == '`' && !source[next..].trim_start().starts_with([',', '}']) {
        return None;
    }
    Some((cursor, end, next))
}

fn ident_start(source: &str, i: usize) -> bool {
    source[..i]
        .chars()
        .next_back()
        .is_none_or(|prev| !prev.is_ascii_alphanumeric() && prev != '_')
}

fn topic_boundary(source: &str, i: usize) -> bool {
    ident_start(source, i)
        && !matches!(
            source[i + "Topic".len()..].chars().next(),
            Some(ch) if ch.is_ascii_alphanumeric() || ch == '_'
        )
}

fn skip_ws(source: &str, mut i: usize) -> usize {
    while let Some(ch) = source[i..].chars().next() {
        if !ch.is_whitespace() {
            break;
        }
        i += ch.len_utf8();
    }
    i
}

fn skip_go_string(source: &str, i: &mut usize, quote: char) {
    let rest = &source[*i..];
    if quote == '`' {
        *i += rest.find('`').map(|end| end + 1).unwrap_or(rest.len());
        return;
    }
    let mut escaped = false;
    for (offset, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            *i += offset + ch.len_utf8();
            return;
        }
    }
    *i = source.len();
}
