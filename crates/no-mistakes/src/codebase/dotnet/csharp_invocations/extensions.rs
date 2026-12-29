//! Reduced extension syntax is only a possible reference. Keep it out of the
//! confirmed call graph and of other symbol queries.
mod shape;
use super::resolve_helpers::{lookup_local, namespace_visible};
use super::types::{CSharpCallKind, CSharpCallableDecl, CSharpInvocation, CSharpLocalKind};
use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
pub(super) use shape::MethodShape;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(crate) fn extension_callers(
    facts: &DotnetFactMap,
    target: &Path,
    name: &str,
) -> BTreeSet<PathBuf> {
    let extensions: Vec<_> = facts.files[target]
        .invocations
        .decls
        .iter()
        .filter(|d| d.name == name && d.shape.extension)
        .collect();
    if extensions.is_empty() {
        return BTreeSet::new();
    }
    let index = Index::new(facts, name);
    let mut paths = BTreeSet::new();
    for file in facts.files.values().filter(|f| f.path != target) {
        let invs = &file.invocations;
        let scope = std::cell::OnceCell::new();
        let locals = std::cell::OnceCell::new();
        let visible = |decl: &CSharpCallableDecl, call: &CSharpInvocation| {
            index.visible(facts, file, decl.namespace.as_deref(), call)
        };
        for call in &invs.invocations {
            let CSharpCallKind::Member { member, .. } = &call.kind else {
                continue;
            };
            let count = call.arguments.len();
            if member != name
                || !extensions
                    .iter()
                    .any(|d| d.shape.fits(count) && visible(d, call))
            {
                continue;
            }
            let allowed = scope.get_or_init(|| dotnet_file_scope(facts, file));
            if !allowed.iter().any(|p| {
                facts
                    .projects
                    .get(p)
                    .is_some_and(|project| project.compile_files.contains(target))
            }) {
                break;
            }
            let receiver = known_receiver(invs, call, &locals);
            if receiver.is_some_and(|ty| {
                index.instances.iter().any(|(owner, d)| {
                    owner.project.as_ref().is_some_and(|p| allowed.contains(p))
                        && d.shape.fits(count)
                        && matches_owner(d, ty, visible(d, call))
                })
            }) {
                continue;
            }
            paths.insert(file.path.clone());
            break;
        }
    }
    paths
}

struct Index<'a> {
    globals: HashMap<&'a PathBuf, BTreeSet<&'a str>>,
    instances: Vec<(&'a DotnetFileFacts, &'a CSharpCallableDecl)>,
}

impl<'a> Index<'a> {
    fn new(facts: &'a DotnetFactMap, name: &str) -> Self {
        let mut globals = HashMap::<_, BTreeSet<&str>>::new();
        let mut instances = Vec::new();
        for file in facts.files.values() {
            if let Some(project) = &file.project {
                globals.entry(project).or_default().extend(
                    file.invocations
                        .namespace_usings
                        .iter()
                        .filter(|u| u.is_global)
                        .map(|u| u.namespace.as_str()),
                );
            }
            for decl in &file.invocations.decls {
                if decl.name == name && decl.shape.instance && !decl.conditional {
                    instances.push((file, decl));
                }
            }
        }
        Self { globals, instances }
    }

    fn visible(
        &self,
        facts: &DotnetFactMap,
        file: &DotnetFileFacts,
        ns: Option<&str>,
        call: &CSharpInvocation,
    ) -> bool {
        ns.is_none()
            || ns == call.namespace.as_deref()
            || ns.is_some_and(|ns| {
                file.project.as_ref().is_some_and(|p| {
                    self.globals.get(p).is_some_and(|set| set.contains(ns))
                        || facts
                            .projects
                            .get(p)
                            .is_some_and(|project| project.usings.contains(ns))
                }) || file.invocations.namespace_usings.iter().any(|u| {
                    u.namespace == ns
                        && namespace_visible(
                            u.enclosing_namespace.as_deref(),
                            u.is_global,
                            call.namespace.as_deref(),
                        )
                })
            })
    }
}

fn known_receiver<'a>(
    invs: &'a super::types::CSharpFileInvocations,
    call: &'a CSharpInvocation,
    locals: &std::cell::OnceCell<ScopedBindingIndex<'a, super::types::CSharpLocalBinding>>,
) -> Option<&'a str> {
    let CSharpCallKind::Member {
        receiver_chain,
        receiver_created_type,
        is_this,
        ..
    } = &call.kind
    else {
        return None;
    };
    if *is_this {
        call.owner_type.as_deref()
    } else if let [ident] = receiver_chain.as_slice() {
        let index = locals.get_or_init(|| {
            ScopedBindingIndex::build(&invs.locals, |b| Some((b.block_id, b.name.as_str())))
        });
        lookup_local(invs, index, call.block_id, ident, call.start_byte).and_then(|b| {
            match &b.kind {
                CSharpLocalKind::Value { type_name } => type_name.as_deref(),
                _ => None,
            }
        })
    } else {
        receiver_created_type.as_deref()
    }
}

fn matches_owner(decl: &CSharpCallableDecl, ty: &str, visible: bool) -> bool {
    let Some(owner) = decl.owner_type.as_deref() else {
        return false;
    };
    (visible && owner == ty)
        || decl.namespace.as_ref().is_some_and(|ns| {
            ty.strip_prefix(ns).and_then(|rest| rest.strip_prefix('.')) == Some(owner)
        })
}
