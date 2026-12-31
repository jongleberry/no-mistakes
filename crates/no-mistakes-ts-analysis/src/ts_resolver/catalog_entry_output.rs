// Only package entry lookup needs implicit output paths. Keep them out of
// graph-wide emit projections, which require an explicit layout.
struct ImplicitEmit {
    composite: bool,
    jsx_preserve: bool,
}

impl EffectiveConfig {
    fn implicit_emit(&self) -> Option<ImplicitEmit> {
        (self.no_emit != Some(true)
            && self.emit_declaration_only != Some(true)
            && (self.out_dir.is_none() || self.root_dir.is_none()))
        .then_some(ImplicitEmit {
            composite: self.composite == Some(true),
            jsx_preserve: self.jsx_preserve == Some(true),
        })
    }
}

impl TsConfigCatalog {
    /// Resolve a single runtime entry when TypeScript emits beside the
    /// source or infers the root from the project's non-declaration inputs.
    #[doc(hidden)]
    pub fn implicit_entry_output<'a>(
        &self,
        source: &Path,
        visible: impl Iterator<Item = &'a PathBuf>,
    ) -> Option<PathBuf> {
        let owner = &self.configs[self.silent_selection(source)?];
        let emit = owner.implicit_emit.as_ref()?;
        if !owner.owns_source(source) {
            return None;
        }
        let ext = emitted_output_extension(source, emit.jsx_preserve)?;
        let Some(out) = &owner.matcher.out_dir else {
            return Some(source.with_extension(ext));
        };
        let mut root = source.parent()?;
        if emit.composite {
            root = &owner.matcher.dir;
        } else {
            for file in visible {
                if !file.starts_with(root)
                    && emitted_output_extension(file, false).is_some()
                    && owner.owns_source(file)
                {
                    while !file.starts_with(root) {
                        root = root.parent()?;
                    }
                }
            }
        }
        Some(out.join(source.strip_prefix(root).ok()?).with_extension(ext))
    }
}
