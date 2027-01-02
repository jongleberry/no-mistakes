use super::super::super::default_features::closure;
use super::{FxHashMap, Path, PathBuf, PathSet, RustPackageMeta, WorkspaceResolution};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use toml::Value;
mod edges;
mod platform;
pub(super) use edges::dependencies;

#[derive(Default, Clone)]
pub struct Features {
    pub(crate) active: BTreeSet<String>,
    pub(crate) defaults: BTreeSet<String>,
    pub(crate) host: BTreeSet<String>,
    required: BTreeMap<(&'static str, String), Vec<String>>,
}

impl Features {
    pub fn active_non_default(&self, include_host: bool) -> impl Iterator<Item = &String> {
        self.active
            .iter()
            .chain(self.host.iter().filter(move |_| include_host))
            .filter(|feature| !self.defaults.contains(*feature))
    }

    pub(crate) fn record(&mut self, flag: &'static str, name: &str, item: &Value) {
        if let Some(list) = item.get("required-features").and_then(Value::as_array) {
            let names = list
                .iter()
                .filter_map(Value::as_str)
                .filter(|f| !self.defaults.contains(*f))
                .map(String::from)
                .collect();
            self.required.insert((flag, name.to_owned()), names);
        }
    }

    pub fn missing(&self, flag: &'static str, name: &str) -> String {
        self.required(flag, name)
            .iter()
            .filter(|f| !self.active.contains(*f))
            .cloned()
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn required(&self, flag: &'static str, name: &str) -> &[String] {
        self.required
            .get(&(flag, name.to_owned()))
            .map_or(&[], Vec::as_slice)
    }
}

#[derive(Default)]
pub(super) struct Requests<'a> {
    edges: FxHashMap<&'a Path, Vec<edges::Edge<'a>>>,
    workspaces: Vec<PathSet>,
}

impl<'a> Requests<'a> {
    pub(super) fn new(raw: &FxHashMap<PathBuf, Value>, res: &WorkspaceResolution) -> Self {
        let mut workspaces = Vec::new();
        for (root, value) in raw.iter().filter(|(_, v)| v.get("workspace").is_some()) {
            let mut members = PathSet::default();
            let patterns =
                super::super::workspace_deps_resolve::workspace_patterns(value, "members");
            let mut pending = vec![root.clone()];
            if let Some(patterns) = patterns {
                pending.extend(
                    raw.keys()
                        .filter(|dir| {
                            dir.strip_prefix(root)
                                .is_ok_and(|rel| patterns.is_match(rel))
                        })
                        .cloned(),
                );
            }
            while let Some(dir) = pending.pop() {
                if !dir.starts_with(root)
                    || super::parse::is_excluded(root, &dir, &res.ws_excludes)
                    || !members.insert(dir.clone())
                {
                    continue;
                }
                if let Some(manifest) = raw.get(&dir) {
                    pending.extend(super::member_paths(
                        root,
                        &value["workspace"],
                        &dir,
                        manifest,
                    ));
                }
            }
            workspaces.push(members);
        }
        Self {
            workspaces,
            ..Default::default()
        }
    }

    // A selected member has its own defaults even if a consumer opts out.
    // Other path dependencies only receive what a live edge requests.
    pub(super) fn apply(
        self,
        raw: &'a FxHashMap<PathBuf, Value>,
        metas: &mut FxHashMap<PathBuf, RustPackageMeta>,
        packages: &FxHashMap<PathBuf, super::super::Package>,
        files: &PathSet,
    ) {
        for members in &self.workspaces {
            self.resolve(raw, metas, members);
        }
        for (dir, meta) in metas {
            let manifest = &raw[dir];
            let (defaults, conditional) =
                super::super::super::default_features::default_features(manifest);
            meta.conditional = conditional;
            meta.features.defaults = defaults.iter().copied().map(String::from).collect();
            let mut active = defaults;
            meta.features
                .active
                .extend(meta.features.defaults.iter().cloned());
            let unified = meta.features.active.clone();
            active.extend(unified.iter().map(String::as_str));
            meta.targets = super::super::targets_extract::extract_manifest_targets(
                dir,
                &meta.name,
                packages.get(dir),
                files,
                manifest,
                &mut meta.features,
                &active,
            );
        }
    }

    // Keep each invocation's roots and host build units separate. A path
    // dependency can itself be the root of an entirely different workspace.
    fn resolve(
        &self,
        raw: &'a FxHashMap<PathBuf, Value>,
        metas: &mut FxHashMap<PathBuf, RustPackageMeta>,
        members: &PathSet,
    ) {
        let mut enabled = FxHashMap::default();
        let mut pending = VecDeque::new();
        for dir in members {
            if let Some((path, manifest)) =
                raw.get_key_value(dir).filter(|_| metas.contains_key(dir))
            {
                let key = (path.as_path(), false);
                enabled.insert(key, closure(manifest, true, ["default"]));
                pending.push_back(key);
            }
        }
        while let Some(key @ (dir, host)) = pending.pop_front() {
            for edge in self.edges.get(dir).into_iter().flatten() {
                let Some(requests) =
                    edge.forward(&enabled[&key], members.contains(dir) && !host, &raw[dir])
                else {
                    continue;
                };
                let next = (edge.to, host || edge.host);
                if enabled
                    .get(&next)
                    .is_some_and(|set| requests.iter().all(|f| set.contains(f)))
                {
                    continue;
                }
                enabled
                    .entry(next)
                    .or_default()
                    .extend(closure(&raw[edge.to], true, requests));
                pending.push_back(next);
            }
        }
        for ((dir, host), active) in enabled {
            if members.contains(dir) {
                let meta = metas.get_mut(dir).unwrap();
                let set = if host {
                    &mut meta.features.host
                } else {
                    &mut meta.features.active
                };
                set.extend(active.into_iter().map(String::from));
            }
        }
    }
}
