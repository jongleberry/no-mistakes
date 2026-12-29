//! Reduced extension syntax is only a possible reference. Keep it out of the
//! confirmed call graph and of other symbol queries.
mod owners;
mod receiver;
mod shape;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
use super::access::accessible_from;
use super::resolve_helpers::namespace_visible;
use super::types::{CSharpCallKind, CSharpCallableDecl, CSharpInvocation};
use crate::codebase::dependencies::graph::dotnet_file_scope;
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::fx::{fx_map, FxHashMap};
use receiver::Bindings;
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
        let bindings = Bindings::new(invs);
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
            let receiver = bindings
                .known_receiver(call)
                .and_then(|ty| index.receiver_owner(facts, file, call, ty, allowed));
            if receiver.is_some_and(|ty| {
                index.candidates(ty).any(|(owner, d)| {
                    owner.project.as_ref().is_some_and(|p| allowed.contains(p))
                        && d.shape.fits(count)
                        && bindings.arguments_match(call, d)
                        && accessible_from(owner.project == file.project, d, call) == Some(true)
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

type Instance<'a> = (&'a DotnetFileFacts, &'a CSharpCallableDecl);

struct Index<'a> {
    owners: owners::Owners<'a>,
    globals: HashMap<&'a PathBuf, BTreeSet<(&'a str, bool)>>,
    instances: FxHashMap<&'a str, Vec<Instance<'a>>>,
}

impl<'a> Index<'a> {
    fn new(facts: &'a DotnetFactMap, name: &str) -> Self {
        let mut owners = owners::Owners::default();
        let mut globals = HashMap::<_, BTreeSet<(&str, bool)>>::new();
        let mut instances: FxHashMap<_, Vec<_>> = fx_map();
        for file in facts.files.values() {
            owners.add(file);
            if let Some(project) = &file.project {
                globals.entry(project).or_default().extend(
                    file.invocations
                        .namespace_usings
                        .iter()
                        .filter(|u| u.is_global)
                        .map(|u| (u.namespace.as_str(), u.conditional)),
                );
            }
            for decl in &file.invocations.decls {
                if decl.name != name || !decl.shape.instance || decl.conditional {
                    continue;
                }
                if let Some((owner, _)) = decl.base_scope.rsplit_once('.') {
                    instances.entry(owner).or_default().push((file, decl));
                }
            }
        }
        Self {
            owners,
            globals,
            instances,
        }
    }

    fn candidates(&self, ty: &str) -> impl Iterator<Item = Instance<'a>> + '_ {
        self.instances.get(ty).into_iter().flatten().copied()
    }

    fn visible(
        &self,
        facts: &DotnetFactMap,
        file: &DotnetFileFacts,
        ns: Option<&str>,
        call: &CSharpInvocation,
    ) -> bool {
        namespace_visible(ns, false, call.namespace.as_deref())
            || ns.is_some_and(|ns| {
                file.project.as_ref().is_some_and(|p| {
                    self.globals
                        .get(p)
                        .is_some_and(|set| set.contains(&(ns, false)) || set.contains(&(ns, true)))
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
