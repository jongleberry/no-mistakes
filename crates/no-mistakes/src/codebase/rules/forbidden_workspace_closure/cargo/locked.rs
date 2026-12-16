use super::{edges::Edge, git, manifest::Member, registry::{Registries, Registry}, Dependency, Nodes, PackageNode, SourceStore};
mod sources;
use anyhow::{anyhow, ensure, Result};
use no_mistakes_lockfile::lockfile::{parse_cargo_dependencies, CargoRecord, CargoUnusedPatch};
use semver::{Version, VersionReq};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Lock {
    path: PathBuf,
    packages: Vec<CargoRecord>,
    unused_patches: Vec<CargoUnusedPatch>,
    unversioned: bool,
    explicit_master: crate::fx::FxHashSet<url::Url>,
    registries: Registries,
    patches: std::collections::BTreeMap<String, super::edges::Specs>,
}

impl Lock {
    pub fn load(
        dir: &Path,
        files: &[PathBuf],
        sources: &SourceStore,
        patches: std::collections::BTreeMap<String, super::edges::Specs>,
        registries: Registries,
    ) -> Result<Self> {
        let path = crate::config::resolve(dir, Path::new("Cargo.lock"));
        if !files.contains(&path) {
            return Ok(Self::default());
        }
        let text = sources
            .read_path(&path)
            .map_err(|_| anyhow!("cannot read Cargo.lock"))?;
        let parsed =
            parse_cargo_dependencies(&text).ok_or_else(|| anyhow!("invalid Cargo.lock"))?;
        let unversioned = parsed.version.is_none();
        let explicit_master = if unversioned {
            parsed.records.iter()
                .filter_map(|record| git::explicit_master_repository(record.source.as_deref()?))
                .collect()
        } else {
            Default::default()
        };
        Ok(Self {
            path,
            explicit_master,
            registries,
            packages: parsed.records,
            unused_patches: parsed.unused_patches,
            unversioned,
            patches,
        })
    }

    fn resolve(&self, reference: &str) -> Result<&CargoRecord> {
        let mut parts = reference.splitn(3, ' ');
        let name = parts.next().unwrap_or_default();
        let version = parts.next();
        let source = parts.next();
        let mut found = self.packages.iter().filter(|p| {
            p.name == name
                && version.is_none_or(|v| v == p.version)
                && source
                    .is_none_or(|s| p.source.as_ref().is_some_and(|src| s == format!("({src})")))
        });
        let item = found
            .next()
            .ok_or_else(|| anyhow!("missing Cargo.lock record for {reference}"))?;
        ensure!(
            found.next().is_none(),
            "ambiguous Cargo.lock record for {reference}"
        );
        Ok(item)
    }

    pub fn external(
        &self,
        name: &str,
        member: &Member,
        edge: &Edge,
        nodes: &mut Nodes,
    ) -> Result<Dependency> {
        let owner = self
            .packages
            .iter()
            .find(|p| p.name == name && p.version == member.version && p.source.is_none())
            .ok_or_else(|| {
                anyhow!(
                    "resolve {name} -> {} with an up-to-date Cargo.lock",
                    edge.name
                )
            })?;
        let requirement = edge
            .requirement
            .as_deref()
            .map(VersionReq::parse)
            .transpose()
            .map_err(|_| anyhow!("invalid requirement for {}", edge.name))?;
        let registry = if edge.source.git.is_some() {
            None
        } else {
            Some(Registry::resolve(edge.registry.as_deref(), &self.registries)
                .ok_or_else(|| anyhow!(
                        "cannot prove Cargo registry '{}' for {name} -> {}; declare its index in repository Cargo configuration",
                        edge.registry.as_deref().unwrap_or("crates-io"),
                        edge.name
                    ))?)
        };
        let mut candidates = Vec::new();
        for reference in &owner.dependencies {
            if reference.split_whitespace().next() != Some(&edge.name) {
                continue;
            }
            let record = self.resolve(reference)?;
            let source_match = self.source_match(edge, record, registry);
            if source_match == sources::SourceMatch::None
                || (source_match == sources::SourceMatch::Patch && self.unused_patch(record))
            {
                continue;
            }

            if requirement
                .as_ref()
                .is_none_or(|req| Version::parse(&record.version).is_ok_and(|v| req.matches(&v)))
            {
                candidates.push(record);
            }
        }
        let [record] = candidates.as_slice() else {
            return Err(anyhow!(
                "expected one locked version of {} from {name}",
                edge.name
            ));
        };
        let dep = dependency(record);
        self.expand(record, nodes)?;
        Ok(dep)
    }

    fn unused_patch(&self, record: &CargoRecord) -> bool {
        self.unused_patches.iter().any(|patch| {
            patch.name == record.name
                && patch.version == record.version
                && patch.source == record.source
        })
    }

    fn expand(&self, start: &CargoRecord, nodes: &mut Nodes) -> Result<()> {
        let mut pending = vec![start];
        while let Some(record) = pending.pop() {
            let id = key(record);
            if nodes.contains_key(&id) {
                continue;
            }
            ensure!(
                record.source.is_some(),
                "unresolved local override for {id}"
            );
            let mut deps = Vec::new();
            for reference in &record.dependencies {
                let child = self.resolve(reference)?;
                deps.push(dependency(child));
                pending.push(child);
            }
            deps.sort_by(|a, b| a.workspace_name.cmp(&b.workspace_name));
            nodes.insert(
                id,
                PackageNode {
                    manifest: self.path.clone(),
                    deps,
                },
            );
        }
        Ok(())
    }
}

fn key(record: &CargoRecord) -> String {
    format!(
        "{}@{} ({})",
        record.name,
        record.version,
        record.source.as_deref().unwrap_or("local")
    )
}

fn dependency(record: &CargoRecord) -> Dependency {
    Dependency {
        name: record.name.clone(),
        resolved_name: Some(format!("{}@{}", record.name, record.version)),
        workspace_name: Some(key(record)),
        field: "Cargo.lock".to_owned(),
    }
}
