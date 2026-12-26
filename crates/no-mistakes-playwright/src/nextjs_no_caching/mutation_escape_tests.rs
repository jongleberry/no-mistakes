use super::extract;
use std::path::Path;

#[test]
fn extract_invalidates_mutated_const_objects_and_tracks_spread_copies() {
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

    // Shallow write on a spread copy (dot, computed, update) keeps source valid; deep writes do not.
    let copies = "const original = { cache: 'no-store' };\n\
const copy = { ...original };\n\
copy.cache = 'force-cache';\n\
copy['cache'] = 'force-cache';\n\
const base = { revalidate: 0 };\n\
const baseCopy = { ...base };\n\
baseCopy.revalidate++;\n\
const shared = { next: { revalidate: 0 } };\n\
const sharedCopy = { ...shared };\n\
sharedCopy.next.revalidate = 60;\n\
const compShared = { next: { revalidate: 0 } };\n\
const compCopy = { ...compShared };\n\
compCopy['next'].revalidate = 60;\n\
export async function load() {\n\
  await fetch('/clean-source', { cache: 'no-store', ...original });\n\
  await fetch('/clean-update', { next: { revalidate: 0, ...base } });\n\
  await fetch('/mutated-deep', { cache: 'no-store', ...shared });\n\
  await fetch('/mutated-comp', { cache: 'no-store', ...compShared });\n\
}\n";
    let copy_findings = extract(Path::new("app/copies.tsx"), copies).unwrap();
    assert_eq!(copy_findings.len(), 2, "{copy_findings:?}");
    assert!(copy_findings
        .iter()
        .all(|f| (f.line == 17 || f.line == 18) && f.unanalyzable));

    // Mutations on shadowed parameters or locals do not invalidate unrelated bindings.
    let shadowed = "function update(opts: RequestInit) { opts.headers = {}; }\n\
const opts = { cache: 'no-store' };\n\
export async function load() {\n\
  await fetch('/clean', { cache: 'no-store', ...opts });\n\
}\n";
    let shadowed_findings = extract(Path::new("app/shadowed.tsx"), shadowed).unwrap();
    assert!(shadowed_findings.is_empty(), "{shadowed_findings:?}");
}

#[test]
fn extract_tracks_member_aliases_nested_refs_and_spread_of_spread() {
    let source = "const a = { next: { revalidate: 60 } };\n\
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
const inner = { revalidate: 60 };\n\
const outer = { next: inner };\n\
inner.revalidate = 0;\n\
const inner2 = { revalidate: 60 };\n\
const outer2 = { next: inner2 };\n\
Object.assign(outer2, {});\n\
const orig = { cache: 'no-store' };\n\
const nestedCopy = { ...{ ...orig } };\n\
nestedCopy.cache = 'force-cache';\n\
export async function load() {\n\
  await fetch('/a', { cache: 'no-store', ...a });\n\
  await fetch('/b', { cache: 'no-store', ...b });\n\
  await fetch('/c', { cache: 'no-store', ...c });\n\
  await fetch('/d', { cache: 'no-store', ...d });\n\
  await fetch('/outer', { cache: 'no-store', ...outer });\n\
  await fetch('/inner2', { next: { revalidate: 0, ...inner2 } });\n\
  await fetch('/clean-sos', { cache: 'no-store', ...orig });\n\
}\n";
    let findings = extract(Path::new("app/member_alias.tsx"), source).unwrap();
    assert_eq!(findings.len(), 6, "{findings:?}");
    assert!(findings.iter().all(|f| f.unanalyzable && f.line <= 30));
}

#[test]
fn extract_invalidates_escaped_bindings_and_non_global_fetch_calls() {
    let escapes = "const arrOpts = { cache: 'force-cache' };\n\
const holders = [arrOpts];\n\
holders[0].cache = 'no-store';\n\
const ctorOpts = { cache: 'force-cache' };\n\
class Reset { constructor(o: RequestInit) { o.cache = 'no-store'; } }\n\
new Reset(ctorOpts);\n\
export const exported = { cache: 'force-cache' };\n\
declare const client: { fetch: (url: string, init: RequestInit) => void };\n\
const clientOpts = { cache: 'force-cache' };\n\
client.fetch('/x', clientOpts);\n\
export async function load() {\n\
  await fetch('/arr', arrOpts);\n\
  await fetch('/arr-spread', { cache: 'force-cache', ...arrOpts });\n\
  await fetch('/ctor', ctorOpts);\n\
  await fetch('/ctor-spread', { cache: 'force-cache', ...ctorOpts });\n\
  await fetch('/exp', exported);\n\
  await fetch('/client-fetch', { cache: 'force-cache', ...clientOpts });\n\
}\n";
    let escape_findings = extract(Path::new("app/escapes.tsx"), escapes).unwrap();
    assert_eq!(escape_findings.len(), 3, "{escape_findings:?}");
    assert!(escape_findings.iter().all(|f| f.unanalyzable));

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
