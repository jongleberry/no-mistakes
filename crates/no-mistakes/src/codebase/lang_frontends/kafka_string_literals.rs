use super::kafka::KafkaFile;
use super::kafka_topic_text::static_topic;
use tree_sitter::Node;

pub(super) fn topic(node: Node<'_>, source: &str, file: KafkaFile) -> Option<String> {
    let decoded = decode(node, source, file)?;
    (!decoded.is_empty() && !decoded.contains(['\n', '\r'])).then_some(decoded)
}

pub(super) fn dart_string(node: Node<'_>, source: &str) -> Option<String> {
    decode(node, source, KafkaFile::Dart)
}

fn decode(node: Node<'_>, source: &str, file: KafkaFile) -> Option<String> {
    if node.has_error() {
        return None;
    }
    let dart = matches!(file, KafkaFile::Dart);
    let literal = if dart {
        let mut cursor = node.walk();
        let mut children = node
            .named_children(&mut cursor)
            .filter(|part| !part.is_extra());
        let literal = children.next()?;
        if children.next().is_some() {
            return None;
        }
        literal
    } else {
        node
    };
    let token = &source[literal.byte_range()];
    if let Some(raw) = token.strip_prefix('r').filter(|_| dart) {
        let (_, body) = delimited(raw, true)?;
        return (!body.contains(['\n', '\r'])).then(|| body.to_owned());
    }
    if !dart && !token.contains('\\') {
        return static_topic(token, file.dollar_scope());
    }
    let (delimiter, body) = delimited(token, dart)?;
    if body.contains(['\n', '\r']) {
        return None;
    }
    let start = literal.start_byte() + delimiter.len();
    let end = start + body.len();
    let ruby_single = !dart && delimiter == "'";
    let mut previous = start;
    let mut decoded = Vec::new();
    let mut cursor = literal.walk();
    for child in literal.named_children(&mut cursor) {
        match child.kind() {
            "interpolation" | "template_substitution" => return None,
            "escape_sequence" => {
                append_text(
                    &mut decoded,
                    source.get(previous..child.start_byte())?,
                    ruby_single,
                )?;
                append_escape(&mut decoded, &source[child.byte_range()], dart, ruby_single)?;
                previous = child.end_byte();
            }
            _ => {}
        }
    }
    append_text(&mut decoded, source.get(previous..end)?, ruby_single)?;
    String::from_utf8(decoded).ok()
}

fn delimited(token: &str, triple: bool) -> Option<(&str, &str)> {
    let delimiters = ["\"\"\"", "'''", "\"", "'"];
    let supported = if triple {
        &delimiters[..]
    } else {
        &delimiters[2..]
    };
    let delimiter = supported
        .iter()
        .copied()
        .find(|delimiter| token.starts_with(delimiter))?;
    Some((
        delimiter,
        token.strip_prefix(delimiter)?.strip_suffix(delimiter)?,
    ))
}

fn append_text(output: &mut Vec<u8>, text: &str, ruby_single: bool) -> Option<()> {
    if text.contains('\\') && (!ruby_single || (text.contains("\\\\") || text.contains("\\'"))) {
        return None;
    }
    output.extend_from_slice(text.as_bytes());
    Some(())
}

fn append_escape(output: &mut Vec<u8>, token: &str, dart: bool, ruby_single: bool) -> Option<()> {
    let escape = token.strip_prefix('\\')?;
    if ruby_single {
        output.extend_from_slice(
            if matches!(escape, "\\" | "'") {
                escape
            } else {
                token
            }
            .as_bytes(),
        );
        return Some(());
    }
    if let Some(unicode) = escape.strip_prefix('u') {
        return append_unicode_escape(output, unicode, dart);
    }
    if let Some(hex) = escape.strip_prefix('x') {
        let byte = u8::from_str_radix(hex, 16).ok()?;
        if dart {
            return append_scalar(output, u32::from(byte));
        }
        output.push(byte);
        return Some(());
    }
    output.push(single_byte_escape(escape, dart)?);
    Some(())
}

fn append_unicode_escape(output: &mut Vec<u8>, unicode: &str, dart: bool) -> Option<()> {
    let Some(list) = unicode
        .strip_prefix('{')
        .and_then(|part| part.strip_suffix('}'))
    else {
        return append_scalar(output, u32::from_str_radix(unicode, 16).ok()?);
    };
    if dart {
        return append_scalar(output, u32::from_str_radix(list, 16).ok()?);
    }
    for code in list.split_ascii_whitespace() {
        append_scalar(output, u32::from_str_radix(code, 16).ok()?)?;
    }
    (!list.trim().is_empty()).then_some(())
}

const COMMON_BYTE_ESCAPES: &[(&str, u8)] = &[
    ("\\", b'\\'),
    ("\"", b'\"'),
    ("'", b'\''),
    ("b", 8),
    ("f", 12),
    ("n", b'\n'),
    ("r", b'\r'),
    ("t", b'\t'),
    ("v", 11),
];

fn single_byte_escape(escape: &str, dart: bool) -> Option<u8> {
    if let Some(byte) = COMMON_BYTE_ESCAPES
        .iter()
        .find_map(|&(encoded, byte)| (escape == encoded).then_some(byte))
    {
        return Some(byte);
    }
    if dart {
        return (escape == "$").then_some(b'$');
    }
    ruby_byte_escape(escape)
}

fn ruby_byte_escape(escape: &str) -> Option<u8> {
    match escape {
        "#" => Some(b'#'),
        "a" => Some(7),
        "e" => Some(27),
        "s" => Some(b' '),
        octal if octal.bytes().all(|byte| (b'0'..=b'7').contains(&byte)) => {
            u8::from_str_radix(octal, 8).ok()
        }
        _ => None,
    }
}

fn append_scalar(output: &mut Vec<u8>, code: u32) -> Option<()> {
    let mut utf8 = [0; 4];
    output.extend_from_slice(char::from_u32(code)?.encode_utf8(&mut utf8).as_bytes());
    Some(())
}
