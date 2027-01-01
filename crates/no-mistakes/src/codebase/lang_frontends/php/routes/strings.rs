use super::{children, Node};

// Let the PHP grammar separate escapes from literal content and interpolation.
// In particular, unknown escapes such as regex \d are literal content.
pub(super) fn decode(node: Node<'_>, source: &str) -> Option<String> {
    let raw = &source[node.byte_range()];
    if node.kind() == "string" {
        return Some(
            raw.strip_prefix('\'')?
                .strip_suffix('\'')?
                .replace(r"\'", "'")
                .replace(r"\\", r"\"),
        );
    }
    if node.kind() != "encapsed_string" {
        return None;
    }
    let mut bytes = Vec::new();
    for part in children(node) {
        let text = &source[part.byte_range()];
        match part.kind() {
            "string_content" => bytes.extend_from_slice(text.as_bytes()),
            "escape_sequence" => match text {
                r"\n" => bytes.push(b'\n'),
                r"\r" => bytes.push(b'\r'),
                r"\t" => bytes.push(b'\t'),
                r"\v" => bytes.push(11),
                r"\e" => bytes.push(27),
                r"\f" => bytes.push(12),
                r"\\" | r#"\""# | r"\$" => bytes.push(text.as_bytes()[1]),
                _ if text.starts_with(r"\x") => {
                    bytes.push(u8::from_str_radix(&text[2..], 16).ok()?);
                }
                _ if text.starts_with(r"\u{") => {
                    let code = u32::from_str_radix(text[3..].strip_suffix('}')?, 16).ok()?;
                    bytes.extend_from_slice(
                        char::from_u32(code)?.encode_utf8(&mut [0; 4]).as_bytes(),
                    );
                }
                _ if text.as_bytes()[1].is_ascii_digit() => {
                    bytes.push(u16::from_str_radix(&text[1..], 8).ok()? as u8);
                }
                _ => bytes.extend_from_slice(text.as_bytes()),
            },
            _ => return None,
        }
    }
    String::from_utf8(bytes).ok()
}
