// Probe exact runtime candidates so a TS sibling cannot hide a JS file
// behind the generic resolver's first match.
fn runtime_candidate(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let mut exact = |file: &Path| resolve(file).filter(|target| target == file);
    if matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("js" | "jsx" | "mjs" | "cjs" | "json")
    ) {
        return exact(path);
    }
    if explicit_replacement(path) {
        return None;
    }
    ["js", "jsx"]
        .into_iter()
        .find_map(|ext| exact(&path.with_added_extension(ext)))
        .or_else(|| {
            ["index.js", "index.jsx"]
                .into_iter()
                .find_map(|file| exact(&path.join(file)))
        })
}

// Only the subpath loader reapplies the package map to a directory's index.
// Its replacements use ordinary file/directory probing, ending the lookup.
fn probe_versioned_subpath(
    path: &Path,
    map: &serde_json::Value,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(file) = probe_versioned_file(path, resolve) {
        return Some(file);
    }
    if let Some(paths) = mapped_paths(map, "index") {
        return versioned_replacement(path, paths, None, resolve)
            .or_else(|| runtime_sibling(path, resolve))
            .or_else(|| resolve(path).filter(|file| !file.starts_with(path)));
    }
    probe_versioned_target(path, resolve)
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

fn probe_versioned_target(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(file) = probe_versioned_file(path, resolve) {
        return Some(file);
    }
    if !explicit_replacement(path) {
        for name in ["index.ts", "index.tsx", "index.d.ts"] {
            if let Some(file) = resolve(&path.join(name)) {
                return Some(file);
            }
        }
    }
    runtime_sibling(path, resolve).or_else(|| resolve(path))
}

// Runtime substitution follows the declaration pass. The replacement list
// still prefers a later TypeScript match over this JavaScript fallback.
fn runtime_sibling(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let ext = path.extension()?.to_str()?;
    let extensions: &[&str] = match ext {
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
