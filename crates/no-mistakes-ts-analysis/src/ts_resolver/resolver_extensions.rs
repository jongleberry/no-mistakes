const EXPLICIT_EXTENSIONS: &[&str] = &[
    "mts", "ts", "tsx", "mjs", "js", "jsx", "cjs", "cts", "json", "css", "scss", "sass", "less",
    "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "txt", "wasm",
];

fn explicit_extension(path: &Path) -> Option<&str> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| EXPLICIT_EXTENSIONS.contains(ext))
}

pub fn has_explicit_non_source_extension(path: &Path) -> bool {
    explicit_extension(path).is_some() && !no_mistakes_ts_facts::extract::is_indexable(path)
}
