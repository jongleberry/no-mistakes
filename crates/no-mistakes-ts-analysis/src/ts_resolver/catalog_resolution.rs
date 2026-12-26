/// Resolve a relative or absolute `extends` value the way the catalog does.
/// After expanding `${configDir}`, try the exact file, then the name with
/// `.json` appended, then a directory's `tsconfig.json`.
pub fn resolve_extended_config(dir: &Path, raw: &str) -> PathBuf {
    let raw = expand_config_dir(raw, dir);
    let candidate = PathBuf::from(&raw);
    let candidate = if candidate.is_absolute() { candidate } else { dir.join(candidate) };
    config_file(normalize_path(&candidate))
}

/// TypeScript probes the exact file and the JSON suffix before our directory fallback.
fn config_file(candidate: PathBuf) -> PathBuf {
    let directory = candidate.is_dir();
    let has_json_suffix = candidate.extension() == Some(std::ffi::OsStr::new("json"));
    if !directory && (has_json_suffix || candidate.is_file()) {
        return candidate;
    }
    let json = with_json_suffix(candidate.clone());
    if directory && (has_json_suffix || !json.is_file()) {
        candidate.join("tsconfig.json")
    } else {
        json
    }
}

/// Appends `.json`: a name such as `tsconfig.base` keeps its `.base`.
fn with_json_suffix(path: PathBuf) -> PathBuf {
    let mut json = path.into_os_string();
    json.push(".json");
    PathBuf::from(json)
}

impl CatalogBuilder<'_> {
    fn resolve_extends(&self, dir: &Path, raw: &str) -> Result<PathBuf, String> {
        let raw = expand_config_dir(raw, dir);
        if raw.starts_with('.') || Path::new(&raw).is_absolute() {
            self.resolve_config_value(dir, &raw)
        } else {
            resolve_package_extends(dir, &raw, self.sources)
        }
    }

    fn resolve_config_value(&self, dir: &Path, raw: &str) -> Result<PathBuf, String> {
        Ok(resolve_extended_config(dir, raw))
    }

    fn invalid_config(&mut self, path: &Path, detail: String) {
        let kind = if detail.contains("extend") || detail.contains("npm tsconfig") {
            TsConfigDiagnosticKind::InvalidExtends
        } else {
            TsConfigDiagnosticKind::InvalidConfig
        };
        self.diagnostics.insert(TsConfigDiagnostic::config(kind, path, detail));
    }
}
