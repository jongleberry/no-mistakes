use super::registry::{Registries, Registry};
use super::Names;
use anyhow::{anyhow, Result};
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Default)]
pub(super) struct Library {
    #[serde(default, rename = "proc-macro", alias = "proc_macro")]
    pub proc_macro: bool,
}

pub(super) type Specs = BTreeMap<String, Spec>;
#[derive(Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum Spec {
    Version(String),
    Detail(Detail),
}
#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "kebab-case")]
pub(super) struct Detail {
    workspace: bool,
    path: Option<PathBuf>,
    package: Option<String>,
    version: Option<String>,
    features: Names,
    optional: bool,
    registry: Option<String>,
    #[serde(flatten)]
    source: super::git::Git,
    #[serde(alias = "default_features")]
    default_features: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub(super) struct Tables {
    dependencies: Specs,
    #[serde(alias = "build_dependencies")]
    build_dependencies: Specs,
    #[serde(alias = "dev_dependencies")]
    dev_dependencies: Specs,
}

pub(super) struct Edge {
    pub kind: &'static str,
    pub alias: String,
    pub name: String,
    pub path: Option<PathBuf>,
    pub registry: Option<String>,
    pub source: super::git::Git,
    pub requirement: Option<String>,
    pub optional: bool,
    pub features: Names,
}

impl Tables {
    pub fn collect(
        self,
        out: &mut Vec<Edge>,
        owner: &Path,
        dir: &Path,
        shared: &Specs,
        edition_2024: bool,
    ) -> Result<()> {
        for (kind, specs) in [
            ("normal", self.dependencies),
            ("build", self.build_dependencies),
            ("dev", self.dev_dependencies),
        ] {
            for (alias, spec) in specs {
                let mut detail = spec.detail();
                let base = if detail.workspace {
                    let parent = shared
                        .get(&alias)
                        .ok_or_else(|| anyhow!("unknown workspace dependency {alias}"))?
                        .detail();
                    detail.features.extend(parent.features);
                    // Workspace features are additive, including an explicit local opt-in.
                    detail.default_features = if edition_2024 {
                        detail.default_features.or(parent.default_features)
                    } else {
                        Some(
                            parent.default_features != Some(false)
                                || detail.default_features == Some(true),
                        )
                    };
                    detail.registry = parent.registry;
                    detail.source = parent.source;
                    detail.path = parent.path;
                    detail.package = parent.package;
                    detail.version = parent.version;
                    dir
                } else {
                    owner
                };
                if detail.default_features != Some(false) {
                    detail.features.insert("default".into());
                }
                let path = detail.path.map(|p| {
                    no_mistakes_core::config::resolve(
                        &no_mistakes_core::codebase::ts_resolver::normalize_path(&base.join(p)),
                        Path::new("Cargo.toml"),
                    )
                });
                out.push(Edge {
                    kind,
                    name: detail.package.unwrap_or_else(|| alias.clone()),
                    alias,
                    path,
                    registry: detail.registry,
                    source: detail.source,
                    requirement: detail.version,
                    optional: detail.optional,
                    features: detail.features,
                });
            }
        }
        Ok(())
    }
}

impl Spec {
    pub fn patches(
        &self,
        alias: &str,
        name: &str,
        version: &str,
        source: &str,
        unversioned: bool,
        registries: &Registries,
    ) -> bool {
        let Self::Detail(detail) = self else {
            return false;
        };
        if detail.package.as_deref().unwrap_or(alias) != name {
            return false;
        }
        if let Some(requirement) = &detail.version {
            let matches = VersionReq::parse(requirement)
                .ok()
                .zip(Version::parse(version).ok())
                .is_some_and(|(requirement, version)| requirement.matches(&version));
            if !matches {
                return false;
            }
        }
        if detail.source.git.is_some() {
            let Some(url) = source
                .strip_prefix("git+")
                .and_then(|source| url::Url::parse(source).ok())
            else {
                return false;
            };
            return detail.source.matches(&url, unversioned);
        }
        detail.registry.as_deref().is_some_and(|name| {
            Registry::resolve(Some(name), registries)
                .is_some_and(|registry| registry.matches_lock(source))
        })
    }

    fn detail(&self) -> Detail {
        match self {
            Self::Version(v) => Detail {
                version: Some(v.clone()),
                ..Default::default()
            },
            Self::Detail(d) => d.clone(),
        }
    }
}
