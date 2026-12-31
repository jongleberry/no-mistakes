use super::{BTreeSet, Path, Requests, Value};

pub(crate) struct Dependency<'a> {
    pub(crate) alias: &'a str,
    pub(crate) spec: &'a Value,
    key: &'a str,
    platform: Option<&'a str>,
}

pub(in super::super) fn dependencies(raw: &Value) -> Vec<Dependency<'_>> {
    let mut entries = Vec::new();
    let targets = raw
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
        .map(|(k, v)| (Some(k.as_str()), v));
    for (platform, table) in std::iter::once((None, raw)).chain(targets) {
        for key in ["dependencies", "build-dependencies", "dev-dependencies"] {
            for (alias, spec) in table
                .get(key)
                .and_then(Value::as_table)
                .into_iter()
                .flatten()
            {
                entries.push(Dependency {
                    alias,
                    spec,
                    key,
                    platform,
                });
            }
        }
    }
    entries
}

pub(super) struct Edge<'a> {
    pub(super) to: &'a Path,
    alias: &'a str,
    optional: bool,
    pub(super) host: bool,
    dev: bool,
    features: Vec<&'a str>,
}

impl<'a> Edge<'a> {
    pub(super) fn forward(
        &self,
        active: &BTreeSet<&'a str>,
        member: bool,
        manifest: &Value,
    ) -> Option<Vec<&'a str>> {
        if self.dev && !member {
            return None;
        }
        let mut on = !self.optional;
        let mut requests = Vec::new();
        for &item in active {
            if let Some((alias, feature)) = item.split_once('/') {
                if alias.trim_end_matches('?') == self.alias {
                    on |= alias == self.alias;
                    requests.push(feature);
                }
            } else if item.strip_prefix("dep:") == Some(self.alias)
                || (item == self.alias
                    && manifest.get("features").and_then(|f| f.get(item)).is_none())
            {
                on = true;
            }
        }
        if !on {
            return None;
        }
        requests.extend(&self.features);
        Some(requests)
    }
}

impl<'a> Requests<'a> {
    pub(in super::super) fn add(
        &mut self,
        dir: &'a Path,
        to: &'a Path,
        root: Option<&'a Value>,
        dep: &Dependency<'a>,
        proc_macro: bool,
    ) {
        let (alias, spec) = (dep.alias, dep.spec);
        let workspace = root.and_then(|r| r.get("workspace"));
        let package = root.and_then(|r| r.get("package"));
        let resolver = workspace
            .and_then(|w| w.get("resolver"))
            .or_else(|| package?.get("resolver"))
            .and_then(Value::as_str);
        let modern = resolver.map_or_else(
            || {
                package
                    .and_then(|p| p.get("edition"))
                    .and_then(|edition| {
                        edition
                            .as_str()
                            .or_else(|| workspace?.get("package")?.get("edition")?.as_str())
                    })
                    .is_some_and(|e| e >= "2021")
            },
            |r| r != "1",
        );
        // Resolver 2 separates host builds. Dev edges are live for workspace tests.
        if modern && dep.platform.is_some_and(super::platform::inactive) {
            return;
        }
        let inherited = workspace
            .filter(|_| spec.get("workspace").and_then(Value::as_bool) == Some(true))
            .and_then(|w| w.get("dependencies")?.get(alias));
        let mut features: Vec<_> = std::iter::once(spec)
            .chain(inherited)
            .filter_map(|v| v.get("features")?.as_array())
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let defaults = |v: &Value| v.get("default-features").and_then(Value::as_bool);
        if defaults(spec) == Some(true)
            || inherited.map_or_else(
                || defaults(spec) != Some(false),
                |base| defaults(base) != Some(false),
            )
        {
            features.push("default");
        }
        self.edges.entry(dir).or_default().push(Edge {
            to,
            alias,
            host: modern && (dep.key == "build-dependencies" || proc_macro),
            dev: dep.key == "dev-dependencies",
            optional: spec.get("optional").and_then(Value::as_bool) == Some(true),
            features,
        });
    }
}
