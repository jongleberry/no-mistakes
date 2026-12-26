use super::{Path, PathBuf, SourceStore};
use crate::fx::FxHashSet;

// Cargo walks upward from its invocation directory. Include member invocations
// and the effective filename, even when hidden files are outside source discovery.
pub(super) fn overrides<'a>(
    root: &'a Path,
    packages: impl Iterator<Item = &'a PathBuf>,
    sources: &SourceStore,
) -> bool {
    let mut seen = FxHashSet::default();
    std::iter::once(root)
        .chain(packages.map(PathBuf::as_path))
        .flat_map(Path::ancestors)
        .filter(|dir| seen.insert(*dir))
        .map(|dir| dir.join(".cargo"))
        .chain(
            std::env::var_os("CARGO_HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from),
        )
        .any(|dir| overrides_in(&dir, sources))
}

fn overrides_in(dir: &Path, sources: &SourceStore) -> bool {
    // Cargo ignores config.toml entirely when the legacy name exists.
    let legacy = dir.join("config");
    let path = if matches!(legacy.try_exists(), Ok(false)) {
        dir.join("config.toml")
    } else {
        legacy
    };
    if matches!(path.try_exists(), Ok(false)) {
        return false;
    }
    // `.is_none_or` returns true on read failure, conservatively assuming overrides exist.
    // ast-grep-ignore: no-discarded-source-read
    sources
        .read_path(&path)
        .ok()
        .and_then(|text| toml::from_str::<toml::Value>(&text).ok())
        .is_none_or(|config| {
            config.get("patch").is_some()
                || config.get("replace").is_some()
                || config.get("include").is_some()
                || config.get("paths").is_some()
        })
}
