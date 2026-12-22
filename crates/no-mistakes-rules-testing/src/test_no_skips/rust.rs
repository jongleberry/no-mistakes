use super::rust_aliases::{ModuleUseIndex, TestPathResolution};
use super::rust_cfg::{attr_segments, cfg_attr_has_ignore, is_always_false_cfg};
use super::rust_children::ModuleStep;
use super::rust_mod_files::{RustModuleFacts, RustModuleFactsLoader};
use super::rust_mod_paths::RustModuleRootKind;
use super::{make_finding, AllowKind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
use syn::{Item, ItemFn};

#[derive(Debug, Clone)]
pub struct RustFileFacts {
    pub(super) module: RustModuleFacts,
    functions: Vec<RustFnFacts>,
}

#[derive(Debug, Clone)]
struct RustFnFacts {
    mod_path: Vec<ModuleStep>,
    name: String,
    attr_paths: Vec<Vec<String>>,
    skips: Vec<RustSkipAttr>,
}

#[derive(Debug, Clone, Copy)]
struct RustSkipAttr {
    line: usize,
    kind: AllowKind,
    detail: RustSkipDetail,
}

#[derive(Debug, Clone, Copy)]
enum RustSkipDetail {
    Ignore,
    CfgAlwaysFalse,
    CfgAttrIgnore,
}

impl RustFileFacts {
    pub fn has_skip_candidates(&self) -> bool {
        self.functions.iter().any(|func| !func.skips.is_empty())
    }
}

pub fn parse_file_facts(source: &str) -> Result<RustFileFacts, String> {
    let parsed = syn::parse_file(source).map_err(|err| err.to_string())?;
    let module = RustModuleFacts::from_items(&parsed.items);
    let mut functions = Vec::new();
    collect_fn_facts(&parsed.items, &[], &mut functions);
    Ok(RustFileFacts { module, functions })
}

pub(super) fn scan(
    display: &str,
    path: &Path,
    source: &str,
) -> Result<Vec<(AllowKind, RuleFinding)>, String> {
    let facts =
        parse_file_facts(source).map_err(|err| format!("failed to parse Rust file: {err}"))?;
    let kind = RustModuleRootKind::Standalone;
    let mut gap = None;
    let findings = scan_facts(display, path, &facts, kind, &mut |_| None, &mut gap);
    gap.map_or(Ok(findings), Err)
}

pub(super) fn scan_facts(
    display: &str,
    path: &Path,
    facts: &RustFileFacts,
    root_kind: RustModuleRootKind,
    load_facts: RustModuleFactsLoader<'_>,
    gap: &mut Option<String>,
) -> Vec<(AllowKind, RuleFinding)> {
    let index = ModuleUseIndex::build(path, &facts.module, root_kind, load_facts);
    scan_in_modules(display, facts, &[(&index, &[])], gap)
}

pub(super) fn scan_in_modules(
    display: &str,
    facts: &RustFileFacts,
    modules: &[(&ModuleUseIndex, &[ModuleStep])],
    gap: &mut Option<String>,
) -> Vec<(AllowKind, RuleFinding)> {
    for (index, prefix) in modules {
        if let Some((_, error)) = index
            .failures
            .iter()
            .find(|(path, _)| path.starts_with(prefix))
        {
            gap.get_or_insert_with(|| error.clone());
        }
    }
    let mut out = Vec::new();
    for func in facts.functions.iter().filter(|func| !func.skips.is_empty()) {
        let mut is_test = false;
        let mut incomplete = None;
        'contexts: for (index, prefix) in modules {
            let current = [*prefix, &func.mod_path].concat();
            for segs in &func.attr_paths {
                match index.resolve_test_path(&current, segs) {
                    TestPathResolution::Test => {
                        is_test = true;
                        break 'contexts;
                    }
                    TestPathResolution::Incomplete(reason) if incomplete.is_none() => {
                        incomplete = Some(reason);
                    }
                    _ => {}
                }
            }
        }
        if is_test {
            emit_skip_findings(func, display, &mut out);
        } else if let Some(reason) = incomplete {
            gap.get_or_insert_with(|| reason.into_message());
        }
    }
    out
}

fn collect_fn_facts(items: &[Item], current_mod: &[ModuleStep], out: &mut Vec<RustFnFacts>) {
    for (position, item) in items.iter().enumerate() {
        match item {
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    let mut child = current_mod.to_vec();
                    child.push(ModuleStep::new(m.ident.to_string(), position));
                    collect_fn_facts(inner, &child, out);
                }
            }
            Item::Fn(func) => out.push(extract_fn_facts(current_mod, func)),
            _ => {}
        }
    }
}

fn extract_fn_facts(current_mod: &[ModuleStep], func: &ItemFn) -> RustFnFacts {
    let mut attr_paths = Vec::with_capacity(func.attrs.len());
    let mut skips = Vec::new();
    for attr in &func.attrs {
        let segs = attr_segments(attr);
        let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
        let line = attr.pound_token.span.start().line;
        if refs.as_slice() == ["ignore"] {
            skips.push(RustSkipAttr {
                line,
                kind: AllowKind::Ignore,
                detail: RustSkipDetail::Ignore,
            });
            continue;
        }
        if refs.as_slice() == ["cfg"] {
            if is_always_false_cfg(attr) {
                skips.push(RustSkipAttr {
                    line,
                    kind: AllowKind::Conditional,
                    detail: RustSkipDetail::CfgAlwaysFalse,
                });
            }
            continue;
        }
        if refs.as_slice() == ["cfg_attr"] {
            if cfg_attr_has_ignore(attr) {
                skips.push(RustSkipAttr {
                    line,
                    kind: AllowKind::Conditional,
                    detail: RustSkipDetail::CfgAttrIgnore,
                });
            }
            continue;
        }
        attr_paths.push(segs);
    }
    RustFnFacts {
        mod_path: current_mod.to_vec(),
        name: func.sig.ident.to_string(),
        attr_paths,
        skips,
    }
}

fn emit_skip_findings(func: &RustFnFacts, display: &str, out: &mut Vec<(AllowKind, RuleFinding)>) {
    let name = &func.name;
    for skip in &func.skips {
        let message = match skip.detail {
            RustSkipDetail::Ignore => format!(
                "Rust test `{name}` is marked `#[ignore]`; fix or remove the skip so CI runs it."
            ),
            RustSkipDetail::CfgAlwaysFalse => format!(
                "Rust test `{name}` is disabled with `#[cfg(any())]`; fix or remove the conditional skip."
            ),
            RustSkipDetail::CfgAttrIgnore => format!(
                "Rust test `{name}` is conditionally ignored with `#[cfg_attr(..., ignore)]`; fix or remove the conditional skip."
            ),
        };
        out.push(make_finding(display, skip.line, skip.kind, message));
    }
}
