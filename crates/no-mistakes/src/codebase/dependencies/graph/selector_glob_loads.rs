/// What `import.meta.glob` loads, for policies that count the users of an export.
#[derive(Default)]
struct GlobLoads {
    /// The files that load the whole module of a runtime export.
    readers: FxHashMap<NodeId, FxHashSet<PathBuf>>,
    /// Calls that may load a code file that cannot be named, and why.
    unknown: Vec<(PathBuf, usize, &'static str)>,
    unread: Vec<UnreadGlob>,
}

/// The part of a glob in `importer` whose matches cannot be named.
pub(crate) struct UnreadGlob {
    pub(crate) importer: PathBuf,
    pub(crate) glob: crate::codebase::dependencies::extract::ComputedGlob,
}

impl GlobLoads {
    fn extend(&mut self, other: Self) {
        for (export, files) in other.readers {
            self.readers.entry(export).or_default().extend(files);
        }
        self.unknown.extend(other.unknown);
        self.unread.extend(other.unread);
    }
}

impl DepGraph {
    /// Files whose `import.meta.glob` loads the module of `export` as a whole.
    /// They are kept apart from `SymbolImport` edges: a glob in a test loads
    /// every export, but does not show that the test is about each of them.
    pub(crate) fn glob_readers(&self, export: &NodeId) -> impl Iterator<Item = &PathBuf> {
        let readers = &self.selector_import_sites.glob_loads.readers;
        readers.get(export).into_iter().flatten()
    }

    pub(crate) fn unknown_glob_loads(&self) -> &[(PathBuf, usize, &'static str)] {
        &self.selector_import_sites.glob_loads.unknown
    }

    pub(crate) fn unread_globs(&self) -> &[UnreadGlob] {
        &self.selector_import_sites.glob_loads.unread
    }
}

const UNNAMED_ALIAS: &str = concat!(
    "Runtime-resolved import.meta.glob alias that no tsconfig `paths` entry names ",
    "(add it there); exports reached through it are unknown",
);
const UNREAD_GLOB: &str =
    "Runtime-resolved import.meta.glob; exports reached through it are unknown";

/// `{ import: "name" }` uses that export, as a named import does. Any other glob
/// can expose every runtime export, as a `require()` that is passed on does.
fn collect_glob_selectors(
    input: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    exported: &ExportedSymbols,
    edges: &mut Vec<Edge>,
    loads: &mut GlobLoads,
) {
    let inputs = &GlobMatchInputs::from(input);
    let mut unknown = std::collections::BTreeMap::new();
    for glob in &facts.namespaces.computed_globs {
        if glob_may_match_code(glob) {
            unknown.insert(glob.line, UNREAD_GLOB);
            loads.unread.push(UnreadGlob {
                importer: importer.to_path_buf(),
                glob: glob.clone(),
            });
        }
    }
    for glob in &facts.namespaces.import_meta_globs {
        let unresolved = inputs.unresolved_patterns(importer, glob);
        if unresolved.iter().any(|raw| may_match_code(raw)) {
            unknown.insert(glob.line, UNNAMED_ALIAS);
        }
        let patterns = known_patterns(inputs, importer, glob);
        let name = glob.import_name.as_deref().filter(|name| *name != "*");
        // An unknown exclusion adds no match to those that count as loaded.
        let known_glob = no_mistakes_ts_facts::extract::ImportMetaGlob {
            patterns: patterns.clone(),
            ..glob.clone()
        };
        if let Some(unread_glob) = unresolved_code_glob(inputs, importer, &known_glob) {
            loads.unread.push(UnreadGlob {
                importer: importer.to_path_buf(),
                glob: unread_glob,
            });
        }
        let Some(rules) = glob_rules(inputs, importer, &patterns, glob.base.as_deref()) else {
            continue;
        };
        let (targets, linked_failed) =
            glob_matched_targets(input.graph_files, &rules, glob.exhaustive, importer);
        if linked_failed {
            unknown.insert(glob.line, UNREAD_GLOB);
            loads.unread.push(UnreadGlob {
                importer: importer.to_path_buf(),
                glob: failed_linked_glob(glob, name),
            });
        }
        for target in targets {
            let file = FileNode::new(input.interner.intern_path(&target));
            let Some(runtime) = exported.runtime.get(&file) else {
                continue;
            };
            let Some(name) = name else {
                for export in runtime {
                    let readers = loads.readers.entry(export.clone()).or_default();
                    readers.insert(importer.to_path_buf());
                }
                continue;
            };
            let export = NodeId::symbol_in(&input.interner, &target, name);
            if runtime.contains(&export) {
                let from = NodeId::file_in(&input.interner, importer);
                edges.push((from, export, EdgeKind::SymbolImport));
            }
        }
    }
    let unknown = unknown.into_iter();
    loads.unknown.extend(
        unknown.map(|(line, reason)| (importer.to_path_buf(), line.max(1) as usize, reason)),
    );
}

/// The patterns without the exclusions under an unknown alias. What the others
/// match is most likely loaded, so it is no test-only export; the call itself is
/// reported as unknown.
fn known_patterns(
    inputs: &GlobMatchInputs<'_>,
    importer: &Path,
    glob: &no_mistakes_ts_facts::extract::ImportMetaGlob,
) -> Vec<String> {
    let unknown = unresolved_alias_inputs(inputs, importer, glob);
    let known =
        |raw: &&String| !raw.starts_with('!') || unknown.iter().all(|(input, _)| input != *raw);
    glob.patterns.iter().filter(known).cloned().collect()
}

/// Whether a computed import is an `import.meta.glob`, which
/// [`collect_glob_selectors`] reads instead.
fn is_computed_glob(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    import: &crate::codebase::dependencies::extract::ExtractedImport,
) -> bool {
    let mut globs = facts.namespaces.computed_globs.iter();
    import.computed
        && globs.any(|glob| glob.line == import.line && glob.specifier == import.specifier)
}

fn may_match_code(pattern: &str) -> bool {
    glob_alternatives(pattern).iter().any(|alternative| {
        literal_glob_extension(alternative)
            .is_none_or(|extension| is_indexable(&Path::new("module").with_extension(extension)))
    })
}

#[doc(hidden)]
pub fn glob_may_match_code(glob: &no_mistakes_ts_facts::extract::ComputedGlob) -> bool {
    glob.patterns.is_empty() || glob.patterns.iter().any(|raw| may_match_code(raw))
}

pub(crate) fn unresolved_code_glob(
    inputs: &GlobMatchInputs<'_>,
    importer: &Path,
    glob: &no_mistakes_ts_facts::extract::ImportMetaGlob,
) -> Option<no_mistakes_ts_facts::extract::ComputedGlob> {
    let unread = inputs.unresolved_patterns(importer, glob);
    if !unread.iter().any(|raw| may_match_code(raw)) {
        return None;
    }
    let import_name = glob.import_name.as_deref().filter(|name| *name != "*");
    Some(no_mistakes_ts_facts::extract::ComputedGlob {
        line: glob.line,
        specifier: String::new(),
        patterns: unread,
        rooted: false,
        import_name: import_name.map(str::to_owned),
        asset_query: glob.asset_query,
    })
}

/// The patterns that the braces stand for, since each may end in another
/// extension. Braces that cannot be expanded stay as they are.
pub(crate) fn glob_alternatives(pattern: &str) -> Vec<String> {
    expand_braces(pattern).unwrap_or_else(|_| vec![pattern.to_owned()])
}

/// The one extension that every match of a glob pattern has, if it says so.
pub(crate) fn literal_glob_extension(pattern: &str) -> Option<&str> {
    let name = pattern.rsplit_once('/').map_or(pattern, |(_, name)| name);
    let (_, extension) = name.rsplit_once('.')?;
    let literal = extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (literal && !extension.is_empty()).then_some(extension)
}
