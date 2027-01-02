mod parsed;

const JS_LINE_TERMINATORS: &[char] = &['\n', '\r', '\u{2028}', '\u{2029}'];

/// Classification of a file's content.
#[derive(Debug, PartialEq, Eq)]
pub enum ContentKind {
    /// The file is blank or contains only whitespace.
    Empty,
    /// The file contains only comments and whitespace (no real code).
    CommentsOnly,
    /// The file contains non-comment, non-whitespace content.
    HasContent,
}

/// Classify the content of a file based on its extension.
///
/// - Blank/whitespace → `Empty`
/// - Known extension where all non-blank lines are comments → `CommentsOnly`
/// - Known extension with at least one non-comment line → `HasContent`
/// - Unknown extension → always `HasContent`
pub fn classify_content(content: &str, ext: &str) -> ContentKind {
    // A byte order mark is an encoding marker, not content.
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    if content.trim().is_empty() {
        return ContentKind::Empty;
    }

    match ext {
        "ts" | "mts" | "cts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            kind(has_content_outside_comments(
                strip_shebang(content),
                Some(("//", JS_LINE_TERMINATORS)),
                matches!(ext, "ts" | "mts" | "cts" | "tsx"),
                "/*",
                "*/",
            ))
        }
        "sql" => kind(has_real_content_block(content, "--")),
        "rs" => kind(parsed::has_real_content_rust(content)),
        "css" | "scss" => kind(has_real_content_block(content, "//")),
        // HTML has the `<!-- -->` comments that Markdown borrows from it.
        "md" | "html" | "htm" => kind(has_real_content_markdown(content)),
        "py" | "pyi" => kind(parsed::has_real_content_python(content)),
        "sh" | "bash" => kind(parsed::has_real_content_shell(content)),
        "yml" | "yaml" => kind(parsed::has_real_content_yaml(content)),
        _ => ContentKind::HasContent,
    }
}

fn kind(has_content: bool) -> ContentKind {
    if has_content {
        ContentKind::HasContent
    } else {
        ContentKind::CommentsOnly
    }
}

fn strip_shebang(content: &str) -> &str {
    if content.starts_with("#!") {
        content
            .split_once(JS_LINE_TERMINATORS)
            .map_or("", |(_, rest)| rest)
    } else {
        content
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReferenceDirective {
    Path(String),
    Types(String),
    Other,
}

/// TypeScript consumes triple-slash references even in otherwise empty declarations.
pub(crate) fn parse_reference_directive(after_slashes: &str) -> Option<ReferenceDirective> {
    let tag = after_slashes.trim_start();
    if !tag.starts_with("<reference") {
        return None;
    }
    // TypeScript stops at the self-closing tag. Let the XML reader locate
    // its end, then validate just that element and its attributes.
    let mut reader = quick_xml::Reader::from_str(tag);
    if !matches!(reader.read_event(), Ok(quick_xml::events::Event::Empty(_))) {
        return None;
    }
    let reference = &tag[..reader.buffer_position() as usize];
    let doc = roxmltree::Document::parse(reference).ok()?;
    let element = doc.root_element();
    if !element.has_tag_name("reference") {
        return None;
    }
    if let Some(path) = element.attribute("path").filter(|v| !v.is_empty()) {
        return Some(ReferenceDirective::Path(path.to_owned()));
    }
    if let Some(types) = element.attribute("types").filter(|v| !v.is_empty()) {
        return Some(ReferenceDirective::Types(types.to_owned()));
    }
    (["types", "path", "lib"]
        .iter()
        .any(|key| element.has_attribute(*key))
        || element.attribute("no-default-lib") == Some("true"))
    .then_some(ReferenceDirective::Other)
}

fn is_reference_directive(line: &str) -> bool {
    line.strip_prefix("///")
        .and_then(parse_reference_directive)
        .is_some()
}

/// C-style (`/* */` with `//`, or SQL's `--`) comments.
fn has_real_content_block(content: &str, line_cmt: &str) -> bool {
    has_content_outside_comments(content, Some((line_cmt, &['\n'])), false, "/*", "*/")
}

fn has_real_content_markdown(content: &str) -> bool {
    has_content_outside_comments(content, None, false, "<!--", "-->")
}

/// Whether anything but whitespace and comments is in `rest`.
///
/// No parser is used: the walk only ever stands between comments, and stops at
/// the first other character. A string opens with such a character, so a
/// delimiter inside one is never read, and one walk serves every language here.
/// An unclosed comment runs to the end of the file. A nested SQL comment
/// ends at the first close, so the file counts as having content.
fn has_content_outside_comments(
    mut rest: &str,
    line_cmt: Option<(&str, &[char])>,
    typescript: bool,
    open: &str,
    close: &str,
) -> bool {
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return false;
        }
        if let Some((_, terminators)) = line_cmt.filter(|(prefix, _)| rest.starts_with(*prefix)) {
            let (line, next) = rest.split_once(terminators).unwrap_or((rest, ""));
            if typescript && is_reference_directive(line) {
                return true;
            }
            rest = next;
            continue;
        }
        if !rest.starts_with(open) {
            return true;
        }
        // From the third byte: `/*/` stays open, and HTML's `<!-->` is closed.
        match rest[2..].find(close) {
            Some(end) => rest = &rest[2 + end + close.len()..],
            None => return false,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
