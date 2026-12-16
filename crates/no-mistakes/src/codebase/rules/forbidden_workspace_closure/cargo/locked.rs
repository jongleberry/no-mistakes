use super::{edges::Edge, manifest::Member, Dependency, Nodes, PackageNode, SourceStore};
use anyhow::{anyhow, ensure, Result};
use no_mistakes_lockfile::lockfile::{parse_cargo_dependencies, CargoRecord};
use semver::{Version, VersionReq};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Lock {
    path: PathBuf,
    packages: Vec<CargoRecord>,
    unversioned: bool,
    patches: std::collections::BTreeMap<String, super::edges::Specs>,
}

impl Lock {
    pub fn load(
        dir: &Path,
        files: &[PathBuf],
        sources: &SourceStore,
        patches: std::collections::BTreeMap<String, super::edges::Specs>,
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
        Ok(Self {
            path,
            packages: parsed.records,
            unversioned: parsed.version.is_none(),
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
        let mut candidates = Vec::new();
        for reference in &owner.dependencies {
            if reference.split_whitespace().next() != Some(&edge.name) {
                continue;
            }
            let record = self.resolve(reference)?;
            if let Some(git) = &edge.source.git {
                let Some(url) = record
                    .source
                    .as_deref()
                    .and_then(|s| s.strip_prefix("git+"))
                    .and_then(|s| url::Url::parse(s).ok())
                else {
                    continue;
                };
                let patched = self.patches.iter().any(|(upstream, specs)| {
                    super::git::same_repository(upstream, git)
                        && specs.iter().any(|(alias, spec)| {
                            spec.patches(alias, &edge.name, &url, self.unversioned)
                        })
                });
                if !edge.source.matches(&url, self.unversioned) && !patched {
                    continue;
                }
            }
            if requirement
                .as_ref()
                .is_none_or(|req| Version::parse(&record.version).is_ok_and(|v| req.matches(&v)))
            {
                candidates.push(record);
            }
        }
        // A named alternative registry needs Cargo configuration to resolve
        // its URL. Only disambiguate the known crates.io identity.
        if candidates.len() > 1 && edge.source.git.is_none() {
            let public = edge.registry.as_deref().is_none_or(|r| r == "crates-io");
            candidates.retain(|p| {
                p.source.as_deref().is_some_and(|s| {
                    s.starts_with("registry+")
                        && (s == "registry+https://github.com/rust-lang/crates.io-index") == public
                })
            });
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
