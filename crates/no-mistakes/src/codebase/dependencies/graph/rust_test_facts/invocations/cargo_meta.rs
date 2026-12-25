use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::codebase::ts_source::SourceStore;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) struct CargoTargetMeta {
    pub(super) pkg_name: String,
    pub(super) lib_name: String,
    pub(super) lib_path: Option<PathBuf>,
    pub(super) explicit_targets: Vec<(PathBuf, String)>,
}

impl CargoTargetMeta {
    fn fallback(default_name: String) -> Self {
        Self {
            pkg_name: default_name.clone(),
            lib_name: default_name,
            lib_path: None,
            explicit_targets: Vec::new(),
        }
    }
}

pub(super) fn read_cargo_targets(
    pkg_root: &Path,
    sources: &SourceStore,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> CargoTargetMeta {
    let default_name = pkg_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("crate")
        .replace('-', "_");
    let manifest_path = pkg_root.join("Cargo.toml");
    let text = match sources.read_path(&manifest_path) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                sources.record_unread_source(&manifest_path, SourceLanguage::Rust, &error);
                parse_errors.insert(manifest_path, error.to_string());
            }
            return CargoTargetMeta::fallback(default_name);
        }
    };
    let Ok(value) = toml::from_str::<toml::Value>(&text) else {
        return CargoTargetMeta::fallback(default_name);
    };
    let pkg_name = value
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .map(|s| s.replace('-', "_"))
        .unwrap_or(default_name);
    let lib = value.get("lib");
    let lib_name = lib
        .and_then(|l| l.get("name"))
        .and_then(toml::Value::as_str)
        .map(|s| s.replace('-', "_"))
        .unwrap_or_else(|| pkg_name.clone());
    let lib_path = lib
        .and_then(|l| l.get("path"))
        .and_then(toml::Value::as_str)
        .map(|p| crate::codebase::ts_resolver::normalize_path(&pkg_root.join(p)));
    let mut explicit_targets = Vec::new();
    for section in ["bin", "test", "example", "bench"] {
        if let Some(arr) = value.get(section).and_then(toml::Value::as_array) {
            for item in arr {
                if let Some(p) = item.get("path").and_then(toml::Value::as_str) {
                    let name = item
                        .get("name")
                        .and_then(toml::Value::as_str)
                        .map(|s| s.replace('-', "_"))
                        .unwrap_or_else(|| pkg_name.clone());
                    let norm = crate::codebase::ts_resolver::normalize_path(&pkg_root.join(p));
                    explicit_targets.push((norm, name));
                }
            }
        }
    }
    CargoTargetMeta {
        pkg_name,
        lib_name,
        lib_path,
        explicit_targets,
    }
}
