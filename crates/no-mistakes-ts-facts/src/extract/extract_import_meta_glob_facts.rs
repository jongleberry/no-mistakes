#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportMetaGlob {
    pub patterns: Vec<String>,
    pub eager: bool,
    pub exhaustive: bool,
    pub base: Option<String>,
    /// The literal `import` option, which narrows the load to one export.
    /// `None` and `*` load the whole module.
    pub import_name: Option<String>,
    /// True when `as` or `query` loads text or an asset URL (`raw` / `url`).
    pub asset_query: bool,
    /// Patterns and `base` that only a tsconfig alias can root. The graph, which
    /// has the tsconfig, reports the ones no alias names.
    pub alias_inputs: Vec<String>,
    /// 1-based line of the call.
    pub line: u32,
}

/// An `import.meta.glob` call that also has a computed [`ExtractedImport`] row,
/// told apart from an `import()` by its line and specifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedGlob {
    pub line: u32,
    pub specifier: String,
    /// The literal patterns that can add matches. Empty when they are unknown.
    pub patterns: Vec<String>,
    /// The specifier is one valid glob that Vite scans from the filesystem root.
    pub rooted: bool,
    /// The one export that the glob uses of each match. `None` for the whole
    /// module, and for options that are not read in full.
    pub import_name: Option<String>,
    /// True when `as` or `query` loads text or an asset URL (`raw` / `url`).
    pub asset_query: bool,
}

fn push_computed_glob(
    collector: &mut ImportCollector,
    specifier: &str,
    offset: usize,
    patterns: &[String],
    rooted: bool,
    import_name: Option<&str>,
    asset_query: bool,
) {
    collector.namespace.facts.computed_globs.push(ComputedGlob {
        line: import_line_at(&collector.line_starts, offset),
        specifier: specifier.to_owned(),
        patterns: patterns.iter().filter(|pattern| !pattern.starts_with('!')).cloned().collect(),
        rooted,
        import_name: import_name.filter(|name| *name != "*").map(str::to_owned),
        asset_query,
    });
    collector.push_computed(specifier, ImportKind::Dynamic, offset);
}
