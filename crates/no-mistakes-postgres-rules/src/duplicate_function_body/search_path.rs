mod scan;

pub(super) fn extract(header: &str) -> String {
    let mut index = 0;
    while index < header.len() {
        let next = scan::skip_gap(header, index);
        if next != index {
            index = next;
            continue;
        }
        if scan::word_at(header, index, "set") {
            let after = scan::skip_gap(header, index + 3);
            if scan::word_at(header, after, "search_path") {
                let start = after + "search_path".len();
                return fold(&header[start..scan::clause_end(header, start)]);
            }
        }
        index = scan::skip_token(header, index);
    }
    String::new()
}

pub(super) fn fold(clause: &str) -> String {
    let mut parts = Vec::new();
    let mut index = 0;
    let bytes = clause.as_bytes();
    while index < clause.len() {
        if clause[index..].starts_with("--") {
            index += clause[index..].find('\n').unwrap_or(clause.len() - index);
            continue;
        }
        if clause[index..].starts_with("/*") {
            index = scan::skip_comment(clause, index);
            continue;
        }
        if bytes[index] == b'"' {
            let end = scan::skip_quote(clause, index);
            parts.push(clause[index..end].to_string());
            index = end;
            continue;
        }
        if !scan::name_char_at(clause, index) {
            index += clause[index..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let start = index;
        while index < clause.len() && scan::name_char_at(clause, index) {
            index += clause[index..].chars().next().map_or(1, char::len_utf8);
        }
        parts.push(clause[start..index].to_ascii_lowercase());
    }
    parts.join(" ")
}
