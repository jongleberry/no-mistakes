use super::types::{CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use std::path::PathBuf;

pub(super) type TargetPair = (ResolvedCallTarget, Option<(PathBuf, String)>);

pub(super) enum RepoDeclLookup {
    Found(TargetPair),
    Unknown(&'static str),
    NotFound,
}

pub(super) fn lookup_local<'a>(
    file: &'a CSharpFileInvocations,
    index: &ScopedBindingIndex<'a, CSharpLocalBinding>,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a CSharpLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| {
        matches!(b.kind, CSharpLocalKind::LocalFn { .. }) || b.declared_at <= offset
    })
}

pub(super) fn lookup_member_local<'a>(
    file: &'a CSharpFileInvocations,
    index: &ScopedBindingIndex<'a, CSharpLocalBinding>,
    start_block: usize,
    name: &str,
) -> Option<&'a CSharpLocalBinding> {
    index.lookup(&file.block_parents, start_block, name, |b| b.is_member)
}

pub(super) fn namespace_visible(
    directive_ns: Option<&str>,
    is_global: bool,
    call_ns: Option<&str>,
) -> bool {
    if is_global {
        return true;
    }
    match (directive_ns, call_ns) {
        (None, _) => true,
        (Some(d), Some(c)) => c == d || c.strip_prefix(d).is_some_and(|r| r.starts_with('.')),
        (Some(_), None) => false,
    }
}

pub(super) fn split_ns_export(fq: &str) -> (String, String) {
    let parts: Vec<&str> = fq.split('.').collect();
    if parts.len() >= 3 {
        let split_at = parts.len() - 2;
        (parts[..split_at].join("."), parts[split_at..].join("."))
    } else if let Some((ns, sym)) = fq.rsplit_once('.') {
        (ns.to_string(), sym.to_string())
    } else {
        ("global".to_string(), fq.to_string())
    }
}

pub(super) fn split_external_target(fq: &str) -> TargetPair {
    let (specifier, export_path) = split_ns_export(fq);
    (
        ResolvedCallTarget::ModuleExport {
            specifier: std::sync::Arc::from(specifier),
            export_path: std::sync::Arc::from(export_path),
            repository_target: None,
            callable_id: None,
        },
        None,
    )
}

impl super::resolve::FileResolveCtx<'_> {
    pub(super) fn local(
        &self,
        inv: &super::types::CSharpInvocation,
        name: &str,
    ) -> Option<&CSharpLocalBinding> {
        lookup_local(
            &self.file.invocations,
            self.locals_index,
            inv.block_id,
            name,
            inv.start_byte,
        )
    }

    pub(super) fn expand_alias(&self, call_ns: Option<&str>, name: &str) -> Option<String> {
        let (head, rest) = name
            .split_once('.')
            .map_or((name, None), |(h, r)| (h, Some(r)));
        let mut best_key: Option<(usize, usize)> = None;
        let mut best_targets: Vec<&str> = Vec::new();
        for a in self
            .file
            .invocations
            .using_aliases
            .iter()
            .chain(self.imports.aliases.iter().copied())
            .filter(|a| {
                a.alias == head
                    && namespace_visible(a.enclosing_namespace.as_deref(), a.is_global, call_ns)
            })
        {
            if a.conditional {
                return None;
            }
            let key = (
                usize::from(!a.is_global),
                a.enclosing_namespace.as_ref().map_or(0, String::len),
            );
            match best_key {
                None => {
                    best_key = Some(key);
                    best_targets.push(a.target.as_str());
                }
                Some(k) if key > k => {
                    best_key = Some(key);
                    best_targets.clear();
                    best_targets.push(a.target.as_str());
                }
                Some(k) if key == k && !best_targets.contains(&a.target.as_str()) => {
                    best_targets.push(a.target.as_str());
                }
                _ => {}
            }
        }
        match best_targets.as_slice() {
            [] => Some(name.to_string()),
            [only] => {
                Some(rest.map_or_else(|| (*only).to_string(), |tail| format!("{only}.{tail}")))
            }
            _ => None,
        }
    }

    pub(super) fn visible_type(&self, name: &str) -> bool {
        self.types_by_fq
            .get(name)
            .is_some_and(|files| files.iter().any(|f| self.is_visible(f, name)))
    }

    pub(super) fn resolve_type_fq(
        &self,
        inv: &super::types::CSharpInvocation,
        raw: &str,
    ) -> Option<String> {
        let call_ns = inv.namespace.as_deref();
        let expanded = self.expand_alias(call_ns, raw)?;
        if let Some(ty) = super::predefined::predefined_receiver(&expanded) {
            return Some(format!("System.{ty}"));
        }
        if expanded.ends_with('?') {
            return None;
        }
        if expanded.contains('.') {
            return Some(expanded);
        }
        if let Some(ns) = &inv.namespace {
            let same_ns = format!("{ns}.{expanded}");
            if self.visible_type(&same_ns) {
                return Some(same_ns);
            }
        }
        let mut visible_usings: Vec<&str> = self
            .file
            .invocations
            .namespace_usings
            .iter()
            .chain(self.imports.namespaces.iter().copied())
            .filter(|u| namespace_visible(u.enclosing_namespace.as_deref(), u.is_global, call_ns))
            // The invocation walker already includes global directives and
            // knows which imports depend on a build condition.
            .map(|u| (!u.conditional).then_some(u.namespace.as_str()))
            .collect::<Option<_>>()?;
        if self.source.linked {
            if self.visible_type(&expanded) {
                return Some(expanded);
            }
            visible_usings.extend(self.imports.implicit.iter().copied());
            visible_usings.sort_unstable();
            visible_usings.dedup();
        }
        let mut matches: Vec<String> = visible_usings
            .iter()
            .map(|u| format!("{u}.{expanded}"))
            .filter(|c| self.visible_type(c))
            .collect();
        matches.sort();
        matches.dedup();
        match matches.as_slice() {
            [only] => Some(only.clone()),
            [] if visible_usings.len() == 1 => Some(format!("{}.{expanded}", visible_usings[0])),
            [] => Some(expanded),
            _ => None,
        }
    }
}
