use super::{collect_file_facts_with_sources_and_session, TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::{
    analysis_session::AnalysisSession, ts_resolver::normalize_path, ts_source::SourceStore,
};
use std::path::Path;
use swc_next_markup_parser::{
    parse, span_text, Dialect, EventKind, ParseOptions, SyntaxKind, TokenKind,
};

mod mdx;

fn dialect(path: &Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "vue" => Some(Dialect::Vue),
        "astro" => Some(Dialect::Astro),
        "svelte" => Some(Dialect::Svelte),
        _ => None,
    }
}

fn is_mdx(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("mdx")
}

// Follow only imports of discovered files. Inserting before expanding the next
// frontier also bounds cycles and diamonds to one collection per component.
pub(super) fn expand(
    mut facts: TsFactMap,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    if !plan.needs_import_facts() && !plan.symbols {
        return facts;
    }
    let mut pending = Vec::new();
    let enqueue = |path: &Path, file: &super::super::TsFileFacts, pending: &mut Vec<_>| {
        for import in &file.imports {
            let spec = Path::new(&import.specifier);
            if (dialect(spec).is_some() || is_mdx(spec))
                && (spec.starts_with(".") || spec.starts_with(".."))
            {
                if let Some(parent) = path.parent() {
                    pending.push(normalize_path(&parent.join(spec)));
                }
            }
        }
    };
    for path in sources.inventory().paths().iter() {
        if is_mdx(path) {
            pending.push(path.clone());
        }
    }
    for (path, file) in facts.iter() {
        enqueue(path, file, &mut pending);
    }
    while let Some(path) = pending.pop() {
        if facts.contains_key(&path) || sources.inventory().id_for_path(&path).is_none() {
            continue;
        }
        if crate::invocation::check_timeout().is_err() {
            break;
        }
        session.record_work("ts_facts.files", 1);
        if let Some(file) = collect_file_facts_with_sources_and_session(
            session, &path, plan, context, sources, false,
        ) {
            enqueue(&path, &file, &mut pending);
            facts.insert(path, file);
        }
    }
    facts
}

// Preserve byte offsets and line breaks for OXC and all downstream consumers.
// Only script bodies and Astro frontmatter survive, never markup or CSS.
pub(super) fn script(path: &Path, source: &str) -> Option<(String, Option<String>)> {
    if is_mdx(path) {
        return mdx::script(source);
    }
    let dialect = dialect(path)?;
    let mut bytes: Vec<_> = source
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let mut depth = 0;
    let mut script = false;
    let mut front = false;
    let mut error = None;
    let mut lang = false;
    parse(source, ParseOptions { dialect }, |event| {
        let text = span_text(source, event.span);
        match event.kind {
            EventKind::Start(SyntaxKind::FrontMatter) => front = true,
            EventKind::End(SyntaxKind::FrontMatter) => front = false,
            EventKind::Start(SyntaxKind::Element(_)) => {
                depth += 1;
                script = false;
            }
            EventKind::End(SyntaxKind::Element(_)) => {
                depth -= 1;
                script = false;
            }
            EventKind::Token(TokenKind::TagName) => {
                script = text == "script" && (depth == 1 || dialect == Dialect::Astro);
            }
            EventKind::Token(TokenKind::AttributeName) if script => {
                lang = text == "lang";
                if text == "src" {
                    error = Some("external component script".into());
                }
            }
            EventKind::Token(TokenKind::AttributeText) if script && lang => {
                if !matches!(text, "js" | "ts" | "javascript" | "typescript") {
                    error = Some(format!("unsupported component script language {text}"));
                    script = false;
                }
            }
            EventKind::Token(TokenKind::RawText) if front || script => {
                bytes[event.span.start as usize..event.span.end as usize]
                    .copy_from_slice(text.as_bytes());
            }
            EventKind::Error(kind) => error = Some(format!("component markup: {kind:?}")),
            _ => {}
        }
    });
    Some((String::from_utf8(bytes).ok()?, error))
}
