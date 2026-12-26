use super::extract;
use std::path::Path;

#[test]
fn extract_handles_method_properties_and_nullish_spreads() {
    let source = "export async function load() {\n\
  await fetch('/getter', { cache: 'force-cache', get cache() { return 'no-store'; } });\n\
  await fetch('/method', { next: { revalidate: 60, revalidate() { return 0; } } });\n\
  await fetch('/nullish', { cache: 'force-cache', ...null, ...undefined });\n\
}\n";
    let path = Path::new("app/page.tsx");
    let max = extract(path, source).unwrap();
    assert_eq!(max.len(), 1);
    assert_eq!(max[0].line, 4);
    assert!(!max[0].unanalyzable);

    let low = no_mistakes_ts_facts::ast::with_program(path, source, |program, _| {
        super::low::extract_program(path, source, program)
    })
    .unwrap();
    assert_eq!(low.len(), 3);
    assert!(low.iter().any(|f| f.line == 2 && f.unanalyzable));
    assert!(low.iter().any(|f| f.line == 3 && f.unanalyzable));
    // At low effort, bare `undefined` may be shadowed, so `...undefined` is unanalyzable.
    assert!(low.iter().any(|f| f.line == 4 && f.unanalyzable));
}

#[test]
fn extract_merges_const_objects_uncertain_states_and_next_refs() {
    let source = "declare const unknown: RequestInit;\n\
declare const otherUnknown: RequestInit;\n\
const u = { cache: 'force-cache', ...unknown };\n\
const p = { ...otherUnknown };\n\
const nextCfg = { revalidate: 60 };\n\
const t = ['a'] as const;\n\
const nextUncertain = { revalidate: 0, ...unknown };\n\
export async function load() {\n\
  await fetch('/a', { ...u, ...p });\n\
  await fetch('/b', { ...u, cache: 'no-store' });\n\
  await fetch('/c', { next: { revalidate: 60, ...unknown }, ...p });\n\
  await fetch('/d', { next: nextCfg });\n\
  await fetch('/e', { next: { tags: t } });\n\
  await fetch('/f', { next: nextUncertain });\n\
}\n";
    let findings = extract(Path::new("app/page.tsx"), source).unwrap();
    let by_line: Vec<_> = findings
        .iter()
        .map(|f| (f.line, f.unanalyzable, f.message.as_str()))
        .collect();
    assert_eq!(by_line.len(), 5, "{by_line:?}");
    assert!(by_line.iter().any(|(l, u, _)| *l == 9 && *u));
    assert!(!by_line.iter().any(|(l, _, _)| *l == 10));
    assert!(by_line.iter().any(|(l, u, _)| *l == 11 && *u));
    assert!(by_line
        .iter()
        .any(|(l, u, m)| *l == 12 && !*u && m.contains("next.revalidate")));
    assert!(by_line
        .iter()
        .any(|(l, u, m)| *l == 13 && !*u && m.contains("next.tags")));
    assert!(by_line.iter().any(|(l, u, _)| *l == 14 && *u));
}

#[test]
fn extract_handles_deep_spreads_computed_keys_undefined_and_literal_spreads() {
    // Deeply nested inline spread (depth 30) must stay linear-time and report once.
    let mut nested = "{ cache: 'force-cache' }".to_string();
    for _ in 0..30 {
        nested = format!("{{ ...{nested} }}");
    }
    let deep = format!("export async function load() {{ await fetch('/deep', {nested}); }}\n");
    let deep_findings = extract(Path::new("app/deep.tsx"), &deep).unwrap();
    assert_eq!(deep_findings.len(), 1);
    assert!(!deep_findings[0].unanalyzable);

    // Unknown computed key invalidates preceding settings in write order.
    let computed = "declare const key: string;\n\
export async function load() {\n\
  await fetch('/after', { ...{ cache: 'force-cache', [key]: 'no-store' } });\n\
  await fetch('/re-set', { cache: 'force-cache', [key]: 'no-store', cache: 'no-store' });\n\
  await fetch('/alone', { [key]: 'force-cache' });\n\
}\n";
    let computed_findings = extract(Path::new("app/computed.tsx"), computed).unwrap();
    assert_eq!(computed_findings.len(), 1, "{computed_findings:?}");
    assert_eq!(computed_findings[0].line, 3);
    assert!(computed_findings[0].unanalyzable);

    // Shadowed `undefined` stays unanalyzable at both low and max effort.
    let shadowed_undef = "export function load(undefined: string) {\n\
  return fetch('/x', { cache: undefined });\n\
}\n";
    let path = Path::new("app/undef.tsx");
    let low = no_mistakes_ts_facts::ast::with_program(path, shadowed_undef, |program, _| {
        super::low::extract_program(path, shadowed_undef, program)
    })
    .unwrap();
    assert_eq!(low.len(), 1, "{low:?}");
    assert!(low[0].unanalyzable);
    let top_undef = "let undefined = 'force-cache';\n\
export function load() { return fetch('/x', { cache: 'force-cache', ...undefined }); }\n";
    let top_max = extract(path, top_undef).unwrap();
    assert_eq!(top_max.len(), 1, "{top_max:?}");
    assert!(top_max[0].unanalyzable);

    // Harmless literal spreads and nullish `next` / `tags` stay clean.
    let harmless = "export async function load() {\n\
  await fetch('/clean', { cache: 'no-store', ...[], ...false, ...0, ...'' });\n\
  await fetch('/cached', { cache: 'force-cache', ...[], ...false, ...0, ...'' });\n\
  await fetch('/numeric-key', { cache: 'no-store', ...{ 0: 'value' } });\n\
  await fetch('/null-next', { next: null });\n\
  await fetch('/undef-next', { next: undefined });\n\
  await fetch('/null-tags', { next: { tags: null } });\n\
  await fetch('/undef-tags', { next: { tags: undefined } });\n\
}\n";
    let harmless_findings = extract(Path::new("app/harmless.tsx"), harmless).unwrap();
    assert_eq!(harmless_findings.len(), 1, "{harmless_findings:?}");
    assert_eq!(harmless_findings[0].line, 3);
    assert!(!harmless_findings[0].unanalyzable);
}

#[test]
fn extract_verifies_global_undefined_against_semantic_bindings() {
    let hoisted = "if (true) { var undefined = { cache: 'no-store' }; }\n\
fetch('/x', { ...{ cache: 'force-cache', ...undefined } });\n";
    let hoisted_findings = extract(Path::new("app/hoisted.tsx"), hoisted).unwrap();
    assert_eq!(hoisted_findings.len(), 1, "{hoisted_findings:?}");
    assert!(hoisted_findings[0].unanalyzable);

    let forward = "const opts = { cache: 'force-cache', ...undefined };\n\
if (true) { var undefined = { cache: 'no-store' }; }\n\
fetch('/x', opts);\n";
    let forward_findings = extract(Path::new("app/forward.tsx"), forward).unwrap();
    assert_eq!(forward_findings.len(), 1, "{forward_findings:?}");
    assert!(forward_findings[0].unanalyzable);

    let default_fn = "export default function undefined() {}\n\
fetch('/x', { cache: 'force-cache', ...undefined });\n";
    let default_fn_findings = extract(Path::new("app/default_fn.tsx"), default_fn).unwrap();
    assert_eq!(default_fn_findings.len(), 1, "{default_fn_findings:?}");
    assert!(default_fn_findings[0].unanalyzable);

    let per_span = "export function shadowed(undefined: RequestInit) {\n\
  return fetch('/shadowed', { cache: 'force-cache', ...undefined });\n\
}\n\
export function globalCase() {\n\
  return fetch('/global', { cache: 'force-cache', ...undefined });\n\
}\n";
    let per_span_findings = extract(Path::new("app/per_span.tsx"), per_span).unwrap();
    assert_eq!(per_span_findings.len(), 2, "{per_span_findings:?}");
    assert!(per_span_findings
        .iter()
        .any(|f| f.line == 2 && f.unanalyzable));
    assert!(per_span_findings
        .iter()
        .any(|f| f.line == 5 && !f.unanalyzable));
}
