use super::{edges, git, SourceStore};
mod layers;
pub(super) use layers::load;
use std::collections::BTreeMap;

const CRATES_IO_GIT: &str = "https://github.com/rust-lang/crates.io-index";
const CRATES_IO_SPARSE: &str = "sparse+https://index.crates.io/";

pub(super) type Registries = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct CargoConfig {
    pub unreadable: bool,
    pub unknown: bool,
    pub registries: Registries,
    pub patches: BTreeMap<String, edges::Specs>,
}

pub(super) fn lock(
    dir: &std::path::Path,
    files: &[std::path::PathBuf],
    sources: &SourceStore,
    manifest: BTreeMap<String, edges::Specs>,
    config: CargoConfig,
) -> anyhow::Result<Option<super::locked::Lock>> {
    if config.unreadable {
        return Ok(None);
    }
    let patches = if config.unknown {
        BTreeMap::new()
    } else {
        apply_patches(manifest, config.patches)
    };
    let lock = super::locked::Lock::load(dir, files, sources, patches, config.registries)?;
    Ok(Some(lock))
}

fn apply_patches(
    mut base: BTreeMap<String, edges::Specs>,
    overlay: BTreeMap<String, edges::Specs>,
) -> BTreeMap<String, edges::Specs> {
    for (upstream, specs) in overlay {
        merge_patch(&mut base, upstream, specs);
    }
    base
}

fn merge_patch(base: &mut BTreeMap<String, edges::Specs>, upstream: String, specs: edges::Specs) {
    let matching = base
        .keys()
        .filter(|existing| same_upstream(existing, &upstream))
        .cloned()
        .collect::<Vec<_>>();
    if matching.is_empty() {
        base.insert(upstream, specs);
    } else {
        for existing in matching {
            base.entry(existing).or_default().extend(specs.clone());
        }
    }
}

fn same_upstream(a: &str, b: &str) -> bool {
    a == b || (is_crates_io(a) && is_crates_io(b)) || git::same_repository(a, b)
}

fn is_crates_io(upstream: &str) -> bool {
    matches!(upstream, "crates-io" | CRATES_IO_GIT | CRATES_IO_SPARSE)
}

#[derive(Clone, Copy)]
pub(super) enum Registry<'a> {
    CratesIo,
    Named { name: &'a str, index: &'a str },
}

impl<'a> Registry<'a> {
    pub(super) fn resolve(name: Option<&'a str>, registries: &'a Registries) -> Option<Self> {
        match name {
            None | Some("crates-io") => Some(Self::CratesIo),
            Some(name) => Some(Self::Named {
                name,
                index: registries.get(name)?,
            }),
        }
    }

    pub(super) fn matches_lock(self, source: &str) -> bool {
        match self {
            Self::CratesIo => {
                source.strip_prefix("registry+") == Some(CRATES_IO_GIT)
                    || source == CRATES_IO_SPARSE
            }
            Self::Named { index, .. } => match index.split_once('+') {
                Some(("sparse", _)) => source == index,
                _ => source.strip_prefix("registry+") == Some(index),
            },
        }
    }

    pub(super) fn matches_patch(self, upstream: &str) -> bool {
        match self {
            Self::CratesIo => matches!(upstream, "crates-io" | CRATES_IO_GIT | CRATES_IO_SPARSE),
            Self::Named { name, index } => upstream == name || upstream == index,
        }
    }
}
