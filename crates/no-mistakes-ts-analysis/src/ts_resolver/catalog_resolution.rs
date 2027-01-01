/// Resolve a relative or absolute `extends` value the way the catalog does.
/// After expanding `${configDir}`, bare `.` and `..` target that directory's
/// `tsconfig.json`; otherwise try the exact file, then the name with `.json`
/// appended, then a directory's `tsconfig.json`.
pub fn resolve_extended_config(dir: &Path, raw: &str) -> PathBuf {
    let raw = expand_config_dir(raw, dir);
    resolve_extends_path(dir, &raw)
}

fn resolve_extends_path(dir: &Path, raw: &str) -> PathBuf {
    let candidate = PathBuf::from(raw);
    let candidate = if candidate.is_absolute() { candidate } else { dir.join(candidate) };
    let normalized = normalize_path(&candidate);
    if matches!(raw, "." | "..") {
        return normalized.join("tsconfig.json");
    }
    config_file(normalized)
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

type ConfigInputMap = BTreeMap<PathBuf, Vec<(String, Result<PathBuf, String>)>>;

pub type ConfigInputs = Result<Vec<(String, Option<PathBuf>)>, (TsConfigDiagnosticKind, String)>;

/// Reuse the ownership catalog without adding projects to it. Named configs
/// outside its roots still contribute their own direct graph inputs.
pub fn config_inputs(
    catalog: Option<&TsConfigCatalog>,
    path: &Path,
    sources: &dyn crate::source_access::SourceAccess,
) -> ConfigInputs {
    if let Some(inputs) = catalog.and_then(|catalog| catalog.direct_inputs.get(path)) {
        return Ok(inputs.iter().map(|(raw, result)| (raw.clone(), result.clone().ok())).collect());
    }
    let content = sources
        .read_path(path)
        .map_err(|error| (TsConfigDiagnosticKind::InvalidConfig, format!("reading {}: {error}", path.display())))?;
    let value = jsonc_parser::parse_to_serde_value::<Option<serde_json::Value>>(&content, &Default::default())
        .map_err(|error| (TsConfigDiagnosticKind::InvalidConfig, format!("parsing {}: {error}", path.display())))?
        .unwrap_or_default();
    let dir = parent_dir(path);
    Ok(extends_values(&value, path)
        .map_err(|error| (TsConfigDiagnosticKind::InvalidExtends, error))?
        .into_iter()
        .map(|raw| {
            let base = if is_package_extends(&dir, &raw) {
                resolve_package_extends(&dir, &raw, Some(sources)).ok()
            } else {
                Some(resolve_extended_config(&dir, &raw))
            };
            (raw, base)
        })
        .collect())
}
