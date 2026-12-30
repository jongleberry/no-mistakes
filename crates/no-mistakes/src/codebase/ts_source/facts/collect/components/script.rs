use super::dialect;
use std::path::Path;
use swc_next_markup_parser::{
    parse, span_text, Dialect, EventKind, ParseOptions, SyntaxKind, TokenKind,
};

pub(crate) struct ScriptProjection {
    pub(crate) scripts: Vec<String>,
    pub(crate) text: String,
    pub(crate) gap: Option<String>,
    pub(crate) jsx: bool,
    pub(crate) allow_return: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum ScriptAttr {
    #[default]
    None,
    Src,
    Lang,
    Type,
}

#[derive(Default)]
struct ScriptState<'a> {
    browser_only: bool,
    depth: usize,
    in_script: bool,
    front: bool,
    jsx: bool,
    attr: ScriptAttr,
    lang: Option<&'a str>,
    script_type: Option<&'a str>,
    has_src: bool,
    src: Option<&'a str>,
    scripts: Vec<String>,
    error: Option<String>,
}

impl<'a> ScriptState<'a> {
    fn reset_tag(&mut self, in_script: bool) {
        self.in_script = in_script;
        self.browser_only = false;
        self.attr = ScriptAttr::None;
        self.lang = None;
        self.script_type = None;
        self.has_src = false;
    }

    fn processed(&self) -> bool {
        self.in_script && !self.browser_only && is_script_type(self.script_type)
    }

    fn set_attr_name(&mut self, text: &str) {
        self.attr = match text {
            "lang" => ScriptAttr::Lang,
            "type" => ScriptAttr::Type,
            "src" => {
                self.has_src = true;
                ScriptAttr::Src
            }
            _ => ScriptAttr::None,
        };
    }

    fn set_attr_value(&mut self, text: &'a str) {
        match self.attr {
            ScriptAttr::Src => self.src = Some(text),
            ScriptAttr::Lang => self.lang = Some(text),
            ScriptAttr::Type => self.script_type = Some(text),
            ScriptAttr::None => {}
        }
    }

    fn finish_element(&mut self) {
        if self.processed() && self.has_src {
            if let Some(spec) = self.src.map(str::trim) {
                if !spec.starts_with("//") && url::Url::parse(spec).is_err() {
                    self.scripts.push(spec.to_owned());
                }
            } else {
                self.error
                    .get_or_insert_with(|| "external component script".into());
            }
        }
        self.depth -= 1;
        self.reset_tag(false);
    }

    fn copy_body(&mut self, bytes: &mut [u8], range: std::ops::Range<usize>, text: &str) {
        match self.lang.map(str::to_ascii_lowercase).as_deref() {
            None | Some("js" | "ts" | "javascript" | "typescript") => {}
            Some("jsx" | "tsx") => self.jsx = true,
            Some(other) => {
                self.error.get_or_insert_with(|| {
                    format!("unsupported component script language {other}")
                });
                return;
            }
        }
        let end = range.end;
        bytes[range].copy_from_slice(text.as_bytes());
        terminate_block(bytes, end);
    }
}

// Keep a comment and statement boundary in the masked gap after a script body
// or frontmatter without shifting byte offsets or `\n` line numbers.
pub(super) fn terminate_block(bytes: &mut [u8], end: usize) {
    if bytes.get(end..end + 2) == Some(b"  ") {
        bytes[end] = b'\r';
        bytes[end + 1] = b';';
    }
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
// An import-only projection without a graph cannot resolve external scripts.
pub(crate) fn script(path: &Path, source: &str) -> Option<ScriptProjection> {
    let mut projection = project(path, source, false)?;
    if !projection.scripts.is_empty() {
        projection
            .gap
            .get_or_insert_with(|| "external component script".into());
    }
    Some(projection)
}
pub(crate) fn project(path: &Path, source: &str, calls: bool) -> Option<ScriptProjection> {
    if super::is_mdx(path) {
        return super::mdx::script(path, source, calls);
    }
    let dialect = dialect(path)?;
    let mut bytes: Vec<_> = source
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let mut state = ScriptState::default();
    parse(source, ParseOptions { dialect }, |event| {
        let text = span_text(source, event.span);
        let range = event.span.start as usize..event.span.end as usize;
        match event.kind {
            EventKind::Start(SyntaxKind::FrontMatter) => state.front = true,
            EventKind::End(SyntaxKind::FrontMatter) => state.front = false,
            EventKind::Start(SyntaxKind::Element(_)) => {
                state.src = None;
                state.depth += 1;
                state.reset_tag(false);
            }
            EventKind::End(SyntaxKind::Element(_)) => state.finish_element(),
            EventKind::Token(TokenKind::TagName) if !state.in_script => {
                let is_script = text == "script" && (state.depth == 1 || dialect == Dialect::Astro);
                state.reset_tag(is_script);
            }
            EventKind::Token(TokenKind::AttributeName) if state.in_script => {
                // Astro emits scripts with extra attributes or a computed src as HTML.
                state.browser_only |= dialect == Dialect::Astro && text != "src";
                state.set_attr_name(text);
            }
            EventKind::Start(SyntaxKind::Interpolation)
                if state.in_script && dialect == Dialect::Astro =>
            {
                state.browser_only = true;
            }
            EventKind::Token(TokenKind::AttributeText) if state.in_script => {
                state.set_attr_value(text);
            }
            EventKind::Token(TokenKind::RawText) if state.front => {
                let end = range.end;
                bytes[range].copy_from_slice(text.as_bytes());
                terminate_block(&mut bytes, end);
            }
            EventKind::Token(TokenKind::RawText) if state.processed() => {
                state.copy_body(&mut bytes, range, text);
            }
            EventKind::Error(kind) => state.error = Some(format!("component markup: {kind:?}")),
            _ => {}
        }
    });
    Some(ScriptProjection {
        text: String::from_utf8(bytes).ok()?,
        scripts: state.scripts,
        gap: state.error,
        jsx: state.jsx,
        allow_return: dialect == Dialect::Astro,
    })
}
