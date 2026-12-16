use super::{edges, locked, registry, SourceStore};
use anyhow::{anyhow, ensure, Result};
use globset::GlobBuilder;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    workspace: WorkspaceTable,
    lib: edges::Library,
    patch: BTreeMap<String, edges::Specs>,
    package: Option<Package>,
    features: BTreeMap<String, Vec<String>>,
    #[serde(flatten)]
    deps: edges::Tables,
    target: BTreeMap<String, edges::Tables>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct WorkspaceTable {
    resolver: Option<String>,
    members: Vec<String>,
    exclude: Vec<String>,
    dependencies: edges::Specs,
    package: Option<toml::Table>,
}

#[derive(Default, Deserialize)]
struct Package {
    name: String,
    edition: Option<toml::Value>,
    resolver: Option<String>,
    version: Option<toml::Value>,
}

pub(super) struct Member {
    pub path: PathBuf,
    pub version: String,
    pub proc_macro: bool,
    pub features: BTreeMap<String, Vec<String>>,
    pub edges: Vec<edges::Edge>,
}

pub(super) struct Workspace {
    pub members: BTreeMap<String, Member>,
    pub separate_build: bool,
    pub lock: locked::Lock,
}

impl Workspace {
    pub fn local(&self, e: &edges::Edge) -> bool {
        self.members
            .get(&e.name)
            .is_some_and(|m| Some(&m.path) == e.path.as_ref())
    }
}

fn read(path: &Path, root: &Path, sources: &SourceStore) -> Result<Manifest> {
    let file = super::relative_slash_path(root, path);
    let source = sources
        .read_path(path)
        .map_err(|_| anyhow!("cannot read {file}"))?;
    toml::from_str(&source).map_err(|_| anyhow!("invalid Cargo manifest {file}"))
}

fn select(dir: &Path, patterns: &[String], files: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut selected = Vec::new();
    for pattern in patterns {
        let matcher = GlobBuilder::new(pattern.trim_end_matches('/').trim_start_matches("./"))
            .literal_separator(true)
            .build()?
            .compile_matcher();
        let before = selected.len();
        for file in files.iter().filter(|f| f.ends_with("Cargo.toml")) {
            if let Ok(rel) = file.strip_prefix(dir) {
                let parent = rel.parent().unwrap_or(Path::new(""));
                if matcher.is_match(parent) && !parent.as_os_str().is_empty() {
                    selected.push(file.clone());
                }
            }
        }
        ensure!(
            selected.len() > before || pattern == ".",
            "no visible Cargo member matches {pattern}"
        );
    }
    Ok(selected)
}

pub(super) fn load(
    root: &Path,
    path: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Workspace> {
    let dir = path.parent().unwrap_or(root);
    ensure!(
        files.iter().any(|f| f == path),
        "workspace Cargo.toml is missing or outside discovery"
    );
    let mut base = read(path, root, sources)?;
    let patches = std::mem::take(&mut base.patch);
    let ws = std::mem::take(&mut base.workspace);
    let pkg = base.package.as_ref();
    let resolver = ws.resolver.as_ref().or_else(|| pkg?.resolver.as_ref());
    let modern = pkg.is_some_and(|p| matches!(edition(p, &ws), Some("2021" | "2024")));
    let separate_build = resolver.map_or(modern, |v| v != "1");
    let mut paths = select(dir, &ws.members, files)?;
    let excluded = super::scan::build_globset(&ws.exclude)?;
    paths
        .retain(|p| !excluded.is_match(p.parent().unwrap_or(dir).strip_prefix(dir).unwrap_or(dir)));
    let mut pending: BTreeSet<_> = paths.into_iter().collect();
    let mut members = BTreeMap::new();
    let mut seen = BTreeSet::new();
    if base.package.is_some() {
        pending.insert(path.to_owned());
    }
    // Path dependencies inside a workspace are implicit members unless excluded.
    while let Some(file) = pending.pop_first() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let raw = if file == path {
            std::mem::take(&mut base)
        } else {
            read(&file, root, sources)?
        };
        let (name, member) = member(raw, file, dir, &ws)?;
        for edge in &member.edges {
            if let Some(target) = &edge.path {
                if let Ok(rel) = target.strip_prefix(dir) {
                    if !excluded.is_match(rel.parent().unwrap_or(dir)) && files.contains(target) {
                        pending.insert(target.clone());
                    }
                }
            }
        }
        ensure!(
            members.insert(name.clone(), member).is_none(),
            "duplicate Cargo workspace member {name}"
        );
    }
    let config = registry::load(root, dir, sources)?;
    let patches = registry::apply_patches(patches, config.patches);
    let lock = locked::Lock::load(dir, files, sources, patches, config.registries)?;
    Ok(Workspace {
        separate_build,
        members,
        lock,
    })
}

fn edition<'a>(pkg: &'a Package, ws: &'a WorkspaceTable) -> Option<&'a str> {
    let value = pkg.edition.as_ref()?;
    value
        .as_str()
        .or_else(|| ws.package.as_ref()?.get("edition")?.as_str())
}

fn member(
    raw: Manifest,
    path: PathBuf,
    dir: &Path,
    ws: &WorkspaceTable,
) -> Result<(String, Member)> {
    let pkg = raw
        .package
        .ok_or_else(|| anyhow!("member missing [package]"))?;
    let edition_2024 = edition(&pkg, ws) == Some("2024");
    let version = match pkg.version {
        None => "0.0.0".to_owned(),
        Some(toml::Value::String(s)) => s,
        Some(_) => ws
            .package
            .as_ref()
            .and_then(|p| p.get("version"))
            .and_then(toml::Value::as_str)
            .ok_or_else(|| anyhow!("missing workspace version"))?
            .to_owned(),
    };
    let mut edges = Vec::new();
    let owner = path.parent().unwrap_or(dir);
    for table in std::iter::once(raw.deps).chain(raw.target.into_values()) {
        table.collect(&mut edges, owner, dir, &ws.dependencies, edition_2024)?;
    }
    Ok((
        pkg.name,
        Member {
            path,
            version,
            proc_macro: raw.lib.proc_macro,
            features: raw.features,
            edges,
        },
    ))
}
