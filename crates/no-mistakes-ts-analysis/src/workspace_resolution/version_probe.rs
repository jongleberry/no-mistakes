#[derive(Clone, Copy)]
enum VersionPass {
    Types,
    Runtime,
}

impl VersionPass {
    fn file(
        self,
        path: &Path,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        match self {
            Self::Types => probe_versioned_file(path, resolve),
            Self::Runtime => runtime_sibling(path, resolve).or_else(|| {
                ["js", "jsx"].into_iter().find_map(|suffix| {
                    let candidate = path.with_added_extension(suffix);
                    resolve(&candidate).filter(|file| file == &candidate)
                })
            }),
        }
    }

    fn target(
        self,
        path: &Path,
        directory_only: bool,
        directory_map: Option<&serde_json::Value>,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        if !directory_only {
            if let Some(file) = self.file(path, resolve) {
                return Some(file);
            }
        }
        // Only the subpath loader maps the directory index. A replacement
        // probes its own files and index without recursively applying the map.
        if let Some(paths) = directory_map.and_then(|map| mapped_paths(map, "index")) {
            return self.replacements(path, paths, None, resolve);
        }
        self.file(&path.join("index"), resolve)
    }

    fn replacements(
        self,
        dir: &Path,
        paths: Vec<(String, bool)>,
        directory_map: Option<&serde_json::Value>,
        resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        paths.into_iter().find_map(|(path, explicit)| {
            let directory_only = path.ends_with('/');
            let candidate = normalize_path(&dir.join(path));
            if !directory_only && explicit && resolve(&candidate).as_ref() == Some(&candidate) {
                return Some(candidate);
            }
            self.target(&candidate, directory_only, directory_map, resolve)
        })
    }
}

// Probe the type pass before runtime fallbacks. A missing TypeScript entry
// may still have a declaration, including a compound .d.mts or .d.cts name.
fn probe_versioned_file(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let ext = path.extension().and_then(|ext| ext.to_str());
    let suffixes: &[&str] = match ext {
        Some("cjs" | "cts") => &["cts", "d.cts"],
        Some("mjs" | "mts") => &["mts", "d.mts"],
        Some("jsx" | "tsx") => &["tsx", "ts", "d.ts"],
        Some("json") => &["d.json.ts"],
        _ => &["ts", "tsx", "d.ts"],
    };
    let replace = matches!(
        ext,
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "json")
    );
    let mut base = path.to_path_buf();
    if !replace {
        if let Some(suffix) = ext {
            let declaration = path.with_extension(format!("d.{suffix}.ts"));
            if let Some(file) = resolve(&declaration).filter(|file| file == &declaration) {
                return Some(file);
            }
        }
    }
    if matches!(ext, Some("ts" | "mts" | "cts" | "tsx")) {
        if let Some(target) = resolve(path).filter(|file| file == path) {
            return Some(target);
        }
        if path
            .file_stem()
            .is_some_and(|stem| Path::new(stem).extension().is_some_and(|e| e == "d"))
        {
            base.set_extension("");
        }
    }
    for suffix in suffixes {
        let candidate = if replace {
            base.with_extension(suffix)
        } else {
            path.with_added_extension(suffix)
        };
        if let Some(file) = resolve(&candidate).filter(|file| file == &candidate) {
            return Some(file);
        }
    }
    // After stripping a recognized extension, TypeScript also probes the
    // original basename in full, e.g. foo.js.d.ts after foo.d.ts.
    if replace {
        for suffix in ["ts", "tsx", "d.ts"] {
            let candidate = path.with_added_extension(suffix);
            if let Some(file) = resolve(&candidate).filter(|file| file == &candidate) {
                return Some(file);
            }
        }
    }
    None
}

fn runtime_sibling(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let ext = path.extension()?.to_str()?;
    let extensions: &[&str] = match ext {
        "json" => &["json"],
        "cts" | "cjs" => &["cjs"],
        "mts" | "mjs" => &["mjs"],
        "tsx" | "jsx" => &["jsx", "js"],
        "ts" | "js" => &["js", "jsx"],
        _ => return None,
    };
    let mut base = path.with_extension("");
    if matches!(ext, "ts" | "cts" | "mts") && base.extension().is_some_and(|s| s == "d") {
        base.set_extension("");
    }
    extensions.iter().find_map(|suffix| {
        let file = base.with_added_extension(suffix);
        resolve(&file).filter(|target| target == &file)
    })
}
