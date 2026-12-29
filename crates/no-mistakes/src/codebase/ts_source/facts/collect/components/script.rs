use super::dialect;
use std::path::Path;
use swc_next_markup_parser::{
    parse, span_text, Dialect, EventKind, ParseOptions, SyntaxKind, TokenKind,
};

pub(crate) struct ScriptProjection {
    pub(crate) text: String,
    pub(crate) gap: Option<String>,
    pub(crate) jsx: bool,
    pub(crate) allow_return: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScriptAttr {
    None,
    Lang,
    Type,
}

fn is_script_type(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return true;
    };
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "module"
            | "text/javascript"
            | "application/javascript"
            | "text/ecmascript"
            | "application/ecmascript"
    )
}

// Preserve byte offsets and line breaks for OXC and all downstream consumers.
// Only JS/TS script bodies and Astro frontmatter survive, never markup or CSS.
pub(crate) fn script(path: &Path, source: &str) -> Option<ScriptProjection> {
    let dialect = dialect(path)?;
    let mut bytes: Vec<_> = source
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let mut depth = 0;
    let mut in_script = false;
    let mut front = false;
    let mut error = None;
    let mut jsx = false;
    let mut attr = ScriptAttr::None;
    let mut script_lang: Option<&str> = None;
    let mut script_type: Option<&str> = None;
    let mut script_src = false;
    parse(source, ParseOptions { dialect }, |event| {
        let text = span_text(source, event.span);
        match event.kind {
            EventKind::Start(SyntaxKind::FrontMatter) => front = true,
            EventKind::End(SyntaxKind::FrontMatter) => front = false,
            EventKind::Start(SyntaxKind::Element(_)) => {
                depth += 1;
                in_script = false;
                attr = ScriptAttr::None;
                script_lang = None;
                script_type = None;
                script_src = false;
            }
            EventKind::End(SyntaxKind::Element(_)) => {
                if in_script && script_src && is_script_type(script_type) {
                    error.get_or_insert_with(|| "external component script".into());
                }
                depth -= 1;
                in_script = false;
                attr = ScriptAttr::None;
                script_lang = None;
                script_type = None;
                script_src = false;
            }
            EventKind::Token(TokenKind::TagName) if !in_script => {
                in_script = text == "script" && (depth == 1 || dialect == Dialect::Astro);
                attr = ScriptAttr::None;
                script_lang = None;
                script_type = None;
                script_src = false;
            }
            EventKind::Token(TokenKind::AttributeName) if in_script => {
                attr = match text {
                    "lang" => ScriptAttr::Lang,
                    "type" => ScriptAttr::Type,
                    "src" => {
                        script_src = true;
                        ScriptAttr::None
                    }
                    _ => ScriptAttr::None,
                };
            }
            EventKind::Token(TokenKind::AttributeText) if in_script => match attr {
                ScriptAttr::Lang => script_lang = Some(text),
                ScriptAttr::Type => script_type = Some(text),
                ScriptAttr::None => {}
            },
            EventKind::Token(TokenKind::RawText) if front => {
                bytes[event.span.start as usize..event.span.end as usize]
                    .copy_from_slice(text.as_bytes());
            }
            EventKind::Token(TokenKind::RawText) if in_script && is_script_type(script_type) => {
                match script_lang.map(str::to_ascii_lowercase).as_deref() {
                    None | Some("js" | "ts" | "javascript" | "typescript") => {
                        bytes[event.span.start as usize..event.span.end as usize]
                            .copy_from_slice(text.as_bytes());
                    }
                    Some("jsx" | "tsx") => {
                        jsx = true;
                        bytes[event.span.start as usize..event.span.end as usize]
                            .copy_from_slice(text.as_bytes());
                    }
                    Some(other) => {
                        error.get_or_insert_with(|| {
                            format!("unsupported component script language {other}")
                        });
                    }
                }
            }
            EventKind::Error(kind) => error = Some(format!("component markup: {kind:?}")),
            _ => {}
        }
    });
    Some(ScriptProjection {
        text: String::from_utf8(bytes).ok()?,
        gap: error,
        jsx,
        allow_return: dialect == Dialect::Astro,
    })
}
