use super::super::super::declaration_lines::{DeclarationRecords, ReExportAlias};
use super::super::rust_use;
use proc_macro2::Ident;
use syn::UseTree;

pub(super) fn collect_use_exports(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    module: Option<&str>,
    scope: &[String],
    absolute: bool,
    out: &mut DeclarationRecords,
    re_exports: &mut Vec<ReExportAlias>,
) {
    match tree {
        UseTree::Name(name) => {
            let is_self = name.ident == "self";
            let Some(ident) = (if is_self {
                prefix.last().cloned()
            } else {
                Some(name.ident.to_string())
            }) else {
                return;
            };
            let line = name.ident.span().start().line as u32;
            let (src_prefix, segments) = use_segments(prefix, is_self, &ident);
            record_str(out, &ident, line, "re-export");
            re_exports.push(ReExportAlias {
                exported: ident.clone(),
                absolute,
                scope: scope.to_vec(),
                segments,
                resolved: false,
                source_paths: Vec::new(),
                original: ident,
                source_module: qualify_use_prefix(src_prefix, module),
                line,
            });
        }
        UseTree::Rename(rename) => {
            let line = rename.rename.span().start().line as u32;
            record_ident(out, &rename.rename, "re-export");
            let is_self = rename.ident == "self";
            let Some(original) = (if is_self {
                prefix.last().cloned()
            } else {
                Some(rename.ident.to_string())
            }) else {
                return;
            };
            let (src_prefix, segments) = use_segments(prefix, is_self, &original);
            re_exports.push(ReExportAlias {
                exported: rename.rename.to_string(),
                absolute,
                scope: scope.to_vec(),
                segments,
                resolved: false,
                source_paths: Vec::new(),
                original,
                source_module: qualify_use_prefix(src_prefix, module),
                line,
            });
        }
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_use_exports(&path.tree, prefix, module, scope, absolute, out, re_exports);
            prefix.pop();
        }
        UseTree::Group(group) => {
            for item in &group.items {
                collect_use_exports(item, prefix, module, scope, absolute, out, re_exports);
            }
        }
        UseTree::Glob(_) => {}
    }
}

fn use_segments<'a>(
    prefix: &'a [String],
    is_self: bool,
    ident: &str,
) -> (&'a [String], Vec<String>) {
    let unraw = |s: &str| s.strip_prefix("r#").unwrap_or(s).to_owned();
    if is_self {
        (
            &prefix[..prefix.len() - 1],
            prefix.iter().map(|s| unraw(s)).collect(),
        )
    } else {
        let mut segments: Vec<String> = prefix.iter().map(|s| unraw(s)).collect();
        segments.push(unraw(ident));
        (prefix, segments)
    }
}

pub(super) fn record_ident(out: &mut DeclarationRecords, ident: &Ident, kind: &'static str) {
    let line = ident.span().start().line as u32;
    record_str(out, &ident.to_string(), line, kind);
}

fn record_str(out: &mut DeclarationRecords, name: &str, line: u32, kind: &'static str) {
    out.entry((name.to_string(), kind))
        .and_modify(|old| *old = (*old).min(line))
        .or_insert(line);
}

fn qualify_use_prefix(prefix: &[String], module: Option<&str>) -> Option<String> {
    if prefix.is_empty() {
        return None;
    }
    let (kind, rest) = match prefix[0].as_str() {
        "crate" | "super" | "self" => (prefix[0].as_str(), &prefix[1..]),
        _ => ("self", prefix),
    };
    if rest.is_empty() {
        return match kind {
            "crate" => None,
            "self" => module.map(str::to_string),
            "super" => module.and_then(|m| m.rsplit_once('.').map(|(p, _)| p.to_string())),
            _ => None,
        };
    }
    let qualified = rust_use::qualify_rust_use(kind, &rest.join("."), module);
    (!qualified.is_empty()).then_some(qualified)
}

pub(in super::super) fn template_index(path: &syn::Path) -> Option<usize> {
    template_argument(&path.segments.last()?.ident.to_string())
}

pub(in super::super) fn template_argument(name: &str) -> Option<usize> {
    match name {
        "write" | "writeln" | "assert" | "debug_assert" => Some(1),
        "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
        "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic"
        | "todo" | "unimplemented" | "unreachable" => Some(0),
        _ => None,
    }
}
