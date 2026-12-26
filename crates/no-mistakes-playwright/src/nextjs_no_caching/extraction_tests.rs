use super::extract;
use std::path::Path;

#[test]
fn extract_allows_uncached_fetch_and_dynamic_segment_config() {
    let source = "export const dynamic = 'force-dynamic'\n\
export const revalidate = 0\n\
export async function load() {\n\
  await fetch('/api/a', { cache: 'no-store' })\n\
  await fetch('/api/b', { next: { revalidate: 0 } })\n\
}\n";
    let findings = extract(Path::new("app/good.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_reports_top_level_cache_directive() {
    let source = "'use cache'\nexport const value = 1\n";
    let findings = extract(Path::new("app/directive.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("cache directives")));
}

#[test]
fn extract_ignores_unrelated_unstable_cache_method() {
    let source = "const local = { unstable_cache() { return 1 } }\n\
export const value = local.unstable_cache()\n";
    let findings = extract(Path::new("app/local.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_reports_next_cache_namespace_unstable_cache_call() {
    let source = "import * as cache from 'next/cache'\n\
export const value = cache.unstable_cache(async () => 1)\n";
    let findings = extract(Path::new("app/cache.ts"), source).unwrap();

    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("namespace imports")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("unstable_cache")));
}

#[test]
fn extract_reports_next_cache_default_import() {
    let source = "import cache from 'next/cache'\n";
    let findings = extract(Path::new("app/cache.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("default imports")));
}

#[test]
fn extract_reports_next_cache_side_effect_import() {
    let source = "import 'next/cache'\n";
    let findings = extract(Path::new("app/cache.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("side-effect imports")));
}

#[test]
fn extract_ignores_dynamic_or_uncached_option_shapes() {
    let source = "const key = 'cache'\n\
const opts = {}\n\
export const cacheComponents = 'no'\n\
export const fetchCache = 'auto'\n\
export const dynamic = 'auto'\n\
export async function load() {\n\
  await fetch('/api/a', { ...opts, [key]: 'force-cache', next: opts })\n\
  await fetch('/api/b', { next: { ...opts, [key]: 1, revalidate: true } })\n\
}\n\
export default { ...opts, [key]: true, cacheComponents: 'yes' }\n";
    let findings = extract(Path::new("app/good.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_ignores_cached_options_for_locally_bound_fetch() {
    for source in [
        "import fetch from './client'\nfetch('/api', { cache: 'force-cache', next: { revalidate: 60 } })\n",
        "import { request as fetch } from './client'\nfetch('/api', { cache: 'force-cache', next: { revalidate: 60 } })\n",
        "import * as fetch from './client'\nfetch('/api', { cache: 'force-cache', next: { revalidate: 60 } })\n",
        "const fetch = makeClient()\nfetch('/api', { cache: 'force-cache', next: { revalidate: 60 } })\n",
    ] {
        let findings = extract(Path::new("app/page.tsx"), source).unwrap();
        assert!(findings.is_empty());
    }
}

#[test]
fn extract_ignores_non_cache_export_and_import_shapes() {
    let source = "import { notCache } from 'next/cache'\n\
const cfg = {}\n\
const { cacheLife } = cfg\n\
let nextConfig\n\
export const { dynamic } = cfg\n\
export const { fetchCache = 'auto' } = cfg\n\
export let revalidate\n\
export const revalidate = '60'\n\
export const fetchCache = 1\n\
export const dynamicValue = 'force-static'\n\
export default function config() {}\n";
    let findings = extract(Path::new("next.config.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_reports_named_segment_config_reexports() {
    let source = "const revalidate = 60\n\
export { revalidate }\n";
    let findings = extract(Path::new("app/page.ts"), source).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 2);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("revalidate")));
}

#[test]
fn extract_reports_route_segment_cache_config_exports() {
    let source = "const cfg = {}\n\
export const { revalidate } = cfg\n\
export let runtime\n\
export const revalidate = false\n\
export const fetchCache = 'force-cache'\n\
export const dynamic = 'error'\n";
    let findings = extract(Path::new("src/app/page.ts"), source).unwrap();

    assert_eq!(findings.len(), 3);
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("revalidate")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("fetchCache")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("dynamic")));
}

#[test]
fn extract_ignores_non_banned_route_segment_config_shapes() {
    let source = "export const fetchCache = value\n\
export const dynamic = value\n\
export const revalidate = value\n";
    let findings = extract(Path::new("app/route.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_ignores_segment_config_exports_outside_route_segments() {
    let source = "export const revalidate = 60\n";
    let findings = extract(Path::new("app/lib.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_ignores_segment_config_named_like_page_outside_app_router() {
    let source = "export const revalidate = 60\n";
    let findings = extract(Path::new("components/page.ts"), source).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn extract_ignores_named_segment_config_reexports_from_other_modules() {
    let source = "const revalidate = 60\n\
export { revalidate } from './config'\n";
    let findings = extract(Path::new("app/page.ts"), source).unwrap();

    assert!(findings.is_empty());
}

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
fn extract_handles_deep_spreads_computed_keys_mutations_undefined_and_literal_spreads() {
    // 1. Deeply nested inline spread (depth 30) must stay linear-time and report once.
    let mut nested = "{ cache: 'force-cache' }".to_string();
    for _ in 0..30 {
        nested = format!("{{ ...{nested} }}");
    }
    let deep = format!("export async function load() {{ await fetch('/deep', {nested}); }}\n");
    let deep_findings = extract(Path::new("app/deep.tsx"), &deep).unwrap();
    assert_eq!(deep_findings.len(), 1);
    assert!(!deep_findings[0].unanalyzable);

    // 2. Unknown computed key invalidates preceding settings in write order.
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

    // 3. Mutated const objects (property write, delete, Object.assign, alias, method call).
    let mutated = "const a = { cache: 'force-cache' };\n\
a.cache = 'no-store';\n\
const b = { cache: 'force-cache' };\n\
delete b.cache;\n\
const c = { cache: 'force-cache' };\n\
Object.assign(c, { cache: 'no-store' });\n\
const orig = { cache: 'force-cache' };\n\
const alias = orig;\n\
alias.cache = 'no-store';\n\
const tags = ['x'];\n\
tags.pop();\n\
export async function load() {\n\
  await fetch('/a', { cache: 'force-cache', ...a });\n\
  await fetch('/b', { cache: 'force-cache', ...b });\n\
  await fetch('/c', { cache: 'force-cache', ...c });\n\
  await fetch('/alias', { cache: 'force-cache', ...orig });\n\
  await fetch('/tags', { next: { revalidate: 0, tags } });\n\
}\n";
    let mutated_findings = extract(Path::new("app/mutated.tsx"), mutated).unwrap();
    assert_eq!(mutated_findings.len(), 4, "{mutated_findings:?}");
    assert!(mutated_findings.iter().all(|f| f.unanalyzable));

    // 4. Shadowed `undefined` stays unanalyzable at both low and max effort.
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

    // 5. Harmless literal spreads preserve known settings at max effort.
    let harmless = "export async function load() {\n\
  await fetch('/clean', { cache: 'no-store', ...[], ...false, ...0, ...'' });\n\
  await fetch('/cached', { cache: 'force-cache', ...[], ...false, ...0, ...'' });\n\
  await fetch('/numeric-key', { cache: 'no-store', ...{ 0: 'value' } });\n\
}\n";
    let harmless_findings = extract(Path::new("app/harmless.tsx"), harmless).unwrap();
    assert_eq!(harmless_findings.len(), 1, "{harmless_findings:?}");
    assert_eq!(harmless_findings[0].line, 3);
    assert!(!harmless_findings[0].unanalyzable);

    // 6. Shallow write on a spread copy does not invalidate the source; deep writes do.
    let copies = "const original = { cache: 'no-store' };\n\
const copy = { ...original };\n\
copy.cache = 'force-cache';\n\
const shared = { next: { revalidate: 0 } };\n\
const sharedCopy = { ...shared };\n\
sharedCopy.next.revalidate = 60;\n\
export async function load() {\n\
  await fetch('/clean-source', { cache: 'no-store', ...original });\n\
  await fetch('/mutated-deep', { cache: 'no-store', ...shared });\n\
}\n";
    let copy_findings = extract(Path::new("app/copies.tsx"), copies).unwrap();
    assert_eq!(copy_findings.len(), 1, "{copy_findings:?}");
    assert_eq!(copy_findings[0].line, 9);
    assert!(copy_findings[0].unanalyzable);

    // 7. Mutations on shadowed parameters or locals do not invalidate unrelated bindings.
    let shadowed = "function update(opts: RequestInit) { opts.headers = {}; }\n\
const opts = { cache: 'no-store' };\n\
export async function load() {\n\
  await fetch('/clean', { cache: 'no-store', ...opts });\n\
}\n";
    let shadowed_findings = extract(Path::new("app/shadowed.tsx"), shadowed).unwrap();
    assert!(shadowed_findings.is_empty(), "{shadowed_findings:?}");

    // 8. Mutations through member-expression and destructured aliases invalidate owners.
    let member_alias = "const a = { next: { revalidate: 60 } };\n\
const nextA = a.next;\n\
nextA.revalidate = 0;\n\
const b = { next: { revalidate: 60 } };\n\
const { next: nextB } = b;\n\
nextB.revalidate = 0;\n\
const c = { next: { revalidate: 60 } };\n\
let nextC;\n\
nextC = c.next;\n\
nextC.revalidate = 0;\n\
const d = { next: { revalidate: 60 } };\n\
const dCopy = { ...d };\n\
const nextD = dCopy.next;\n\
nextD.revalidate = 0;\n\
export async function load() {\n\
  await fetch('/a', { cache: 'no-store', ...a });\n\
  await fetch('/b', { cache: 'no-store', ...b });\n\
  await fetch('/c', { cache: 'no-store', ...c });\n\
  await fetch('/d', { cache: 'no-store', ...d });\n\
}\n";
    let member_findings = extract(Path::new("app/member_alias.tsx"), member_alias).unwrap();
    assert_eq!(member_findings.len(), 4, "{member_findings:?}");
    assert!(member_findings.iter().all(|f| f.unanalyzable));

    // 9. Escapes via array initializers, constructors, and exports invalidate summaries.
    let escapes = "const arrOpts = { cache: 'force-cache' };\n\
const holders = [arrOpts];\n\
holders[0].cache = 'no-store';\n\
const ctorOpts = { cache: 'force-cache' };\n\
class Reset { constructor(o: RequestInit) { o.cache = 'no-store'; } }\n\
new Reset(ctorOpts);\n\
export const exported = { cache: 'force-cache' };\n\
export async function load() {\n\
  await fetch('/arr', arrOpts);\n\
  await fetch('/arr-spread', { cache: 'force-cache', ...arrOpts });\n\
  await fetch('/ctor', ctorOpts);\n\
  await fetch('/ctor-spread', { cache: 'force-cache', ...ctorOpts });\n\
  await fetch('/exp', exported);\n\
}\n";
    let escape_findings = extract(Path::new("app/escapes.tsx"), escapes).unwrap();
    assert_eq!(escape_findings.len(), 2, "{escape_findings:?}");
    assert!(escape_findings.iter().all(|f| f.unanalyzable));

    // 10. A shadowed `fetch` callee treats its options argument as an escape.
    let shadowed_fetch = "const opts = { cache: 'force-cache' };\n\
function reset(fetch: (url: string, init: RequestInit) => void) { fetch('/x', opts); }\n\
reset((_url, o) => { o.cache = 'no-store'; });\n\
export async function load() {\n\
  await fetch('/x', { cache: 'force-cache', ...opts });\n\
}\n";
    let sf_findings = extract(Path::new("app/shadowed_fetch.tsx"), shadowed_fetch).unwrap();
    assert_eq!(sf_findings.len(), 1, "{sf_findings:?}");
    assert!(sf_findings[0].unanalyzable);
}
