//! Keep speculative signature-impact callers separate from bound uses.
mod usage;
pub(crate) use usage::extension_usage;
mod owners;
mod receiver;
mod shape;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
use super::access::accessible_from;
use super::compilations::Compilation;
use super::types::{CSharpCallKind, CSharpCallableDecl, CSharpInvocation};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::fx::{fx_map, FxHashMap};
use receiver::Bindings;
pub(crate) use shape::MethodShape;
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
    let index = Index::new(facts, |method| method == name);
    let mut paths = BTreeSet::new();
    for source in facts
        .files
        .values()
        .filter(|f| f.path != target)
        .flat_map(|file| file.contexts(facts))
    {
        let file = source.file;
        let invs = &file.invocations;
        let scope = std::cell::OnceCell::new();
        let bindings = Bindings::new(invs);
        let visible = |decl: &CSharpCallableDecl, call: &CSharpInvocation| {
            index.visible(facts, source, decl, call).is_some()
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
            let allowed = scope.get_or_init(|| source.scope(facts));
            if !allowed.iter().any(|p| {
                facts
                    .projects
                    .get(p)
                    .is_some_and(|project| project.compile_files.contains(target))
            }) {
                break;
            }
            if index.instance_wins(facts, source, call, &bindings, allowed) {
                continue;
            }
            paths.insert(file.path.clone());
            break;
        }
    }
    paths
}

fn static_target_matches(target: &str, enclosing_ns: Option<&str>, owner_fq: &str) -> bool {
    if target == owner_fq {
        return true;
    }
    let mut prefix = enclosing_ns;
    while let Some(ns) = prefix {
        if owner_fq
            .strip_prefix(ns)
            .and_then(|rest| rest.strip_prefix('.'))
            == Some(target)
        {
            return true;
        }
        prefix = ns.rsplit_once('.').map(|(parent, _)| parent);
    }
    false
}

type Instance<'a> = (&'a DotnetFileFacts, &'a CSharpCallableDecl);

struct Index<'a> {
    owners: owners::Owners<'a>,
    globals: HashMap<&'a PathBuf, BTreeSet<(&'a str, bool)>>,
    global_statics: HashMap<&'a PathBuf, BTreeSet<(&'a str, bool)>>,
    instances: FxHashMap<&'a str, Vec<Instance<'a>>>,
}

impl<'a> Index<'a> {
    fn new(facts: &'a DotnetFactMap, wanted: impl Fn(&str) -> bool) -> Self {
        let mut owners = owners::Owners::default();
        let mut globals = HashMap::<_, BTreeSet<(&str, bool)>>::new();
        let mut global_statics = HashMap::<_, BTreeSet<(&str, bool)>>::new();
        let mut instances: FxHashMap<_, Vec<_>> = fx_map();
        for file in facts.files.values() {
            owners.add(facts, file);
            for project in file.compilations(facts) {
                globals.entry(project).or_default().extend(
                    file.invocations
                        .namespace_usings
                        .iter()
                        .filter(|u| u.is_global)
                        .map(|u| (u.namespace.as_str(), u.conditional)),
                );
                global_statics.entry(project).or_default().extend(
                    file.invocations
                        .static_usings
                        .iter()
                        .filter(|u| u.is_global)
                        .map(|u| (u.target.as_str(), u.conditional)),
                );
            }
            for decl in &file.invocations.decls {
                if !wanted(&decl.name) || !decl.shape.instance || decl.conditional {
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
            global_statics,
            instances,
        }
    }

    fn candidates(&self, ty: &str) -> impl Iterator<Item = Instance<'a>> + '_ {
        self.instances.get(ty).into_iter().flatten().copied()
    }

    fn visible(
        &self,
        facts: &DotnetFactMap,
        source: Compilation<'_>,
        decl: &CSharpCallableDecl,
        call: &CSharpInvocation,
    ) -> Option<bool> {
        let ns = decl.namespace.as_deref();
        let owner_fq = decl.base_scope.rsplit_once('.').map(|(owner, _)| owner);
        self.visible_in(facts, source, ns, owner_fq, call)
    }
}

impl Index<'_> {
    fn instance_wins<'b>(
        &self,
        facts: &DotnetFactMap,
        source: Compilation<'_>,
        call: &'b CSharpInvocation,
        bindings: &Bindings<'b>,
        allowed: &BTreeSet<PathBuf>,
    ) -> bool {
        let receiver = bindings
            .known_receiver(call)
            .and_then(|ty| self.receiver_owner(facts, source, call, ty, allowed));
        receiver.is_some_and(|ty| {
            self.candidates(ty).any(|(owner, d)| {
                matches!(&call.kind, CSharpCallKind::Member { member, .. } if *member == d.name)
                    && owner.compilations(facts).any(|p| allowed.contains(p))
                    && d.shape.fits(call.arguments.len())
                    && bindings.arguments_match(call, d)
                    && accessible_from(source.owns(facts, owner), d, call) == Some(true)
            })
        })
    }
}
