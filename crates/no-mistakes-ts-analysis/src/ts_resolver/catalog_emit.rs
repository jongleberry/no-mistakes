struct EmitLayout {
    root_dir: PathBuf,
    real_root_dir: PathBuf,
    out_dir: PathBuf,
    jsx_preserve: bool,
}

impl EffectiveConfig {
    fn emit_layout(&self) -> Option<EmitLayout> {
        if self.no_emit == Some(true) || self.emit_declaration_only == Some(true) {
            return None;
        }
        let root_dir = self.root_dir.clone()?;
        let out_dir = self.out_dir.clone()?;
        let real_root_dir = real_path(&root_dir).unwrap_or_else(|| root_dir.clone());
        Some(EmitLayout {
            root_dir,
            real_root_dir,
            out_dir,
            jsx_preserve: self.jsx_preserve.unwrap_or(false),
        })
    }
}

impl TsConfigCatalog {
    /// True when at least one config in this catalog declares both `rootDir`
    /// and `outDir` without `noEmit` or `emitDeclarationOnly`.
    #[doc(hidden)]
    pub fn has_emit_layouts(&self) -> bool {
        self.has_emit_layouts
    }

    /// Return the emitted JS output path for `source` when its owning tsconfig
    /// declares both `rootDir` and `outDir` (directly or via `extends`) and
    /// does not disable JS emission. Returns `None` when the output would match
    /// the source path itself or when `source` is a declaration file.
    #[doc(hidden)]
    pub fn emitted_output_for(&self, source: &Path) -> Option<PathBuf> {
        if !self.has_emit_layouts {
            return None;
        }
        let source = normalize_path(source);
        let config = &self.configs[self.silent_selection(&source)?];
        let layout = config.emit_layout.as_ref()?;
        if !config.owns_source(&source) {
            return None;
        }
        let out_ext = emitted_output_extension(&source, layout.jsx_preserve)?;
        let relative = source
            .strip_prefix(&layout.root_dir)
            .or_else(|_| source.strip_prefix(&layout.real_root_dir))
            .ok()?;
        let emitted = normalize_path(&layout.out_dir.join(relative).with_extension(out_ext));
        (emitted != source).then_some(emitted)
    }

    /// Collect `(source, emitted_output)` pairs for all `sources` that map to
    /// an emitted JS output.
    #[doc(hidden)]
    pub fn emitted_outputs<'a>(
        &self,
        sources: impl IntoIterator<Item = &'a Path>,
    ) -> Vec<(PathBuf, PathBuf)> {
        if !self.has_emit_layouts {
            return Vec::new();
        }
        sources
            .into_iter()
            .filter_map(|source| {
                let emitted = self.emitted_output_for(source)?;
                Some((normalize_path(source), emitted))
            })
            .collect()
    }
}

fn emitted_output_extension(source: &Path, jsx_preserve: bool) -> Option<&'static str> {
    let name = source.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts") {
        return None;
    }
    let ext = source.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "js" => Some("js"),
        "mts" | "mjs" => Some("mjs"),
        "cts" | "cjs" => Some("cjs"),
        "tsx" | "jsx" => Some(if jsx_preserve { "jsx" } else { "js" }),
        _ => None,
    }
}

#[cfg(test)]
#[path = "catalog_emit_tests.rs"]
mod catalog_emit_tests;
