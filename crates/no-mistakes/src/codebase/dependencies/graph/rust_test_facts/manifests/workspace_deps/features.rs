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
    required: BTreeMap<(&'static str, String), Vec<String>>,
}

impl Features {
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
    members: PathSet,
}

impl<'a> Requests<'a> {
    pub(super) fn new(raw: &FxHashMap<PathBuf, Value>, res: &WorkspaceResolution) -> Self {
        let mut members = PathSet::default();
        for (root, value) in raw.iter().filter(|(_, v)| v.get("workspace").is_some()) {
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
        }
        Self {
            members,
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
        let mut enabled = FxHashMap::default();
        let mut pending = VecDeque::new();
        for dir in raw
            .keys()
            .filter(|dir| metas.contains_key(*dir) && self.members.contains(*dir))
        {
            enabled.insert(dir.as_path(), closure(&raw[dir], true, ["default"]));
            pending.push_back(dir.as_path());
        }
        while let Some(dir) = pending.pop_front() {
            for edge in self.edges.get(dir).into_iter().flatten() {
                let Some(requests) = edge.forward(&enabled[dir], self.members.contains(dir)) else {
                    continue;
                };
                if enabled
                    .get(edge.to)
                    .is_some_and(|set| requests.iter().all(|f| set.contains(f)))
                {
                    continue;
                }
                enabled
                    .entry(edge.to)
                    .or_default()
                    .extend(closure(&raw[edge.to], true, requests));
                pending.push_back(edge.to);
            }
        }
        for (dir, meta) in metas {
            let manifest = &raw[dir];
            let (defaults, conditional) =
                super::super::super::default_features::default_features(manifest);
            meta.conditional = conditional;
            meta.features.defaults = defaults.iter().copied().map(String::from).collect();
            let mut active = defaults;
            if self.members.contains(dir) {
                active.extend(enabled.remove(dir.as_path()).unwrap_or_default());
            }
            meta.features.active = active.iter().copied().map(String::from).collect();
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
}
