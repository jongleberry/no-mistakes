use super::{collect_file_facts_with_sources_and_session, TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::{
    analysis_session::AnalysisSession,
    dependencies::graph::TsFactLookup,
    ts_resolver::{normalize_path, ImportResolution},
    ts_source::SourceStore,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use swc_next_markup_parser::{
    parse, span_text, Dialect, EventKind, ParseOptions, SyntaxKind, TokenKind,
};

pub(crate) fn is_component(path: &Path) -> bool {
    dialect(path).is_some()
}

fn dialect(path: &Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "vue" => Some(Dialect::Vue),
        "astro" => Some(Dialect::Astro),
        "svelte" => Some(Dialect::Svelte),
        _ => None,
    }
}

// Expand component imports (relative and tsconfig path aliases) that are not
// yet present in `lookup`, returning only the newly collected component facts.
pub(crate) fn expand_missing_with_resolver(
    seed_paths: &[PathBuf],
    lookup: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    session: &AnalysisSession,
    plan: TsFactPlan,
    context: &TsFactContext,
    sources: &SourceStore,
) -> TsFactMap {
    let mut extra = TsFactMap::from_iter_with_plan_and_inventory(
        std::iter::empty(),
        plan,
        std::sync::Arc::clone(sources.inventory()),
    );
    if !plan.needs_import_facts() && !plan.symbols {
        return extra;
    }
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    let enqueue = |path: &Path, file: &super::super::TsFileFacts, pending: &mut Vec<PathBuf>| {
        for import in &file.imports {
            let spec = &import.specifier;
            if !spec.starts_with('.')
                && !spec.starts_with('/')
                && !resolver.matches_paths_alias(spec, path)
            {
                continue;
            }
            if let Some(target) = resolver.resolve(spec, path) {
                let target = normalize_path(&target);
                if dialect(&target).is_some() {
                    pending.push(target);
                }
            }
        }
    };
    for path in seed_paths {
        if seen.insert(path.clone()) {
            if let Some(file) = lookup.get_ts_facts(path) {
                enqueue(path, file, &mut pending);
            }
        }
    }
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) || sources.inventory().id_for_path(&path).is_none() {
            continue;
        }
        if let Some(existing) = lookup.get_ts_facts(&path) {
            enqueue(&path, existing, &mut pending);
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
            extra.insert(path, file);
        }
    }
    extra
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
            if dialect(spec).is_some() && (spec.starts_with(".") || spec.starts_with("..")) {
                if let Some(parent) = path.parent() {
                    pending.push(normalize_path(&parent.join(spec)));
                }
            }
        }
    };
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
