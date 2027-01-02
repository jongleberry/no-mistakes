use super::{child, HashMap, HashSet, ImportResolution, PathBuf, ResolvedMount};
use crate::server_routes::model::FileFactsMap;
use no_mistakes_ts_analysis::server_routes_extract::model::ForwardTarget;

type Binding<'a> = (&'a PathBuf, &'a str);

pub(super) struct Selection<'a> {
    ancestors: HashSet<Binding<'a>>,
    pub(super) orphan: bool,
    router: bool,
}

impl<'a> Selection<'a> {
    // Walk backwards once from selected files to the exact mounted parents.
    // A filtered-out sibling in the same module does not establish reachability.
    pub(super) fn new(facts: &'a FileFactsMap, mounts: &'a [ResolvedMount]) -> Self {
        let mut parents: HashMap<Binding<'_>, Vec<Binding<'_>>> = HashMap::new();
        let mut pending = Vec::new();
        for mount in mounts {
            let child = (&mount.child_file, mount.child.as_str());
            parents
                .entry(child)
                .or_default()
                .push((&mount.parent_file, &mount.parent));
            if facts
                .get(&mount.child_file)
                .is_some_and(|file| !file.evidence_only)
            {
                pending.push(child);
            }
        }
        let mut ancestors = HashSet::new();
        while let Some(binding) = pending.pop() {
            if ancestors.insert(binding) {
                pending.extend(parents.get(&binding).into_iter().flatten().copied());
            }
        }
        let mut orphan = false;
        let mut router = false;
        for (path, file) in facts {
            if file.evidence_only {
                continue;
            }
            if let Some(name) = child::commonjs_export(file) {
                router = true;
                orphan |= !parents.contains_key(&(path, name.as_str()));
            }
        }
        Self {
            ancestors,
            orphan,
            router,
        }
    }

    pub(super) fn reaches(&self, mount: &ResolvedMount) -> bool {
        self.ancestors.contains(&(&mount.child_file, &mount.child))
    }

    // Forwarding establishes a warning's target, never a proven mount.
    pub(super) fn forwarded(
        &self,
        target: Option<PathBuf>,
        facts: &FileFactsMap,
        resolver: &dyn ImportResolution,
    ) -> bool {
        let mut pending = target
            .map(|path| (path, "default".to_owned()))
            .into_iter()
            .collect::<Vec<_>>();
        let mut seen = HashSet::new();
        while let Some((path, name)) = pending.pop() {
            if !seen.insert((path.clone(), name.clone())) {
                continue;
            }
            let Some(module) = facts.get(&path) else {
                continue;
            };
            if !module.evidence_only {
                return true;
            }
            let mut follow = |source: &str, imported: &str| {
                if let Some(next) = resolver.resolve(source, &path) {
                    pending.push((next, imported.to_owned()));
                }
            };
            if name == "default" {
                let targets = module.commonjs_forwards.as_deref().unwrap_or_default();
                for target in targets {
                    match target {
                        ForwardTarget::Module(source, imported) => follow(source, imported),
                        ForwardTarget::Dynamic
                            if self.orphan || (targets.len() == 1 && self.router) =>
                        {
                            return true
                        }
                        ForwardTarget::Dynamic => {}
                    }
                }
            }
            if let Some((source, imported)) = module.reexports.get(&name) {
                follow(source, imported);
            }
            let local = module.exports.get(&name).or_else(|| {
                module
                    .commonjs_export
                    .as_ref()
                    .filter(|_| name == "default")
            });
            if let Some(local) = local {
                if self.ancestors.contains(&(&path, local.as_str())) {
                    return true;
                }
                if let Some(import) = module.imports.iter().find(|i| &i.local == local) {
                    follow(&import.source, &import.imported);
                }
            }
        }
        false
    }
}
