// Probe the type pass before runtime fallbacks. A missing TypeScript entry
// may still have a declaration, including a compound .d.mts or .d.cts name.
fn probe_versioned_target(
    path: &Path,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let ext = path.extension().and_then(|ext| ext.to_str());
    let suffixes: &[&str] = match ext {
        Some("cjs" | "cts") => &["cts", "d.cts", "cjs"],
        Some("mjs" | "mts") => &["mts", "d.mts", "mjs"],
        Some("jsx" | "tsx") => &["tsx", "ts", "d.ts", "jsx", "js"],
        Some("json") => &["d.json.ts", "json"],
        _ => &["ts", "tsx", "d.ts", "js", "jsx"],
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
    if !replace {
        for name in ["index.ts", "index.tsx", "index.d.ts"] {
            if let Some(file) = resolve(&path.join(name)) {
                return Some(file);
            }
        }
    }
    resolve(path)
}
