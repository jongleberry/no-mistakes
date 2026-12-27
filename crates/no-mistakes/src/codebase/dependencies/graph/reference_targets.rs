// Resolve declaration paths and intern endpoints once. Common identifiers can
// occur in thousands of files, so even one path lookup per match is expensive.
struct ReferenceTargets<'a> {
    facts: &'a LangFactMap,
    declarers: Declarers<'a>,
    nodes: Vec<NodeId>,
    modules: crate::fx::FxHashMap<&'a str, Vec<usize>>,
    stems: crate::fx::FxHashMap<Option<&'a str>, Vec<usize>>,
    pkg_modules: crate::fx::FxHashSet<(&'a str, &'a str)>,
}

impl<'a> ReferenceTargets<'a> {
    fn new(facts: &'a LangFactMap, interner: &PathInterner, kind: EdgeKind) -> Self {
        let mut index = Self {
            facts,
            declarers: Declarers::new(facts, kind),
            nodes: Vec::new(),
            modules: crate::fx::fx_map(),
            stems: crate::fx::fx_map(),
            pkg_modules: crate::fx::fx_set(),
        };
        // The declarers are in this order too, so one number names a file in both.
        for (id, (path, file)) in facts.files.iter().enumerate() {
            index.nodes.push(NodeId::file_in(interner, path));
            if let Some(module) = file.module.as_deref() {
                index.modules.entry(module).or_default().push(id);
                let stem = index.declarers.files[id].stem;
                index.stems.entry(stem).or_default().push(id);
                if let Some(package) = file.package.as_deref() {
                    index.pkg_modules.insert((package, module));
                }
            }
        }
        index
    }

    fn mark_modules(
        &self,
        file: &LangFileFacts,
        imports: &ReferenceImports<'_>,
        visible: &mut [usize],
        source: usize,
    ) {
        let modules = file
            .module
            .as_deref()
            .into_iter()
            .chain(imports.open_modules.iter().copied())
            .filter_map(|module| self.modules.get(module));
        // Exact module matches already have equal stems.
        let stems = imports.stems.iter().filter_map(|stem| self.stems.get(stem));
        for &target in modules.chain(stems).flatten() {
            visible[target] = source;
        }
    }
}

type MatchRow<'a> = (Option<Vec<&'a str>>, Vec<NameMatch>, bool);

struct ReferenceEmitter<'a> {
    targets: ReferenceTargets<'a>,
    // Source ordinals mark membership without clearing a file-sized array per source.
    visible: Vec<usize>,
    emitted: Vec<usize>,
    reached_mod: Vec<usize>,
    /// Cached `name_match` rows keyed by the source's compiling packages.
    match_rows: Vec<MatchRow<'a>>,
    kind: EdgeKind,
    correspondence: Option<&'a crate::codebase::lang_frontends::CorrespondenceFacts>,
}

impl<'a> ReferenceEmitter<'a> {
    fn match_row_index(&mut self, source: usize) -> usize {
        let from = self.targets.declarers.files[source].packages.as_deref();
        if let Some(pos) = self.match_rows.iter().position(|(key, _, _)| key.as_deref() == from) {
            return pos;
        }
        let facts = self.targets.facts;
        let mut has_reached = false;
        let row = self.targets.declarers.files.iter().map(|declarer| {
            let matched = name_match(facts, from, declarer.packages.as_deref());
            has_reached |= matched == NameMatch::Reached;
            matched
        });
        let row: Vec<NameMatch> = row.collect();
        let pos = self.match_rows.len();
        self.match_rows.push((from.map(<[_]>::to_vec), row, has_reached));
        pos
    }

    fn mark_reached_modules(
        &mut self,
        source: usize,
        file: &'a LangFileFacts,
        imports: &ReferenceImports<'_>,
        match_row: &[NameMatch],
    ) {
        let targets = &self.targets;
        let reached = reached_modules(targets.facts, file);
        for &(owner, module) in &reached {
            for &id in targets.modules.get(module).into_iter().flatten() {
                if targets.declarers.files[id].file.package.as_deref() == Some(owner) {
                    self.reached_mod[id] = source;
                }
            }
        }
        let open = imports.open_modules.iter().filter_map(|m| targets.modules.get(m));
        let stems = imports.stems.iter().filter_map(|s| targets.stems.get(s));
        let mut pins = None;
        for &id in open.chain(stems).flatten() {
            if self.reached_mod[id] != source && match_row[id] == NameMatch::Reached {
                let pins = pins
                    .get_or_insert_with(|| module_pins_indexed(&targets.pkg_modules, file, &reached));
                let declarer = &targets.declarers.files[id];
                if !module_pinned_elsewhere(pins, declarer.file, declarer.stem) {
                    self.reached_mod[id] = source;
                }
            }
        }
    }

    fn emit(&mut self, source: usize, edges: &mut Vec<Edge>) {
        let file = self.targets.declarers.files[source].file;
        let row_idx = self.match_row_index(source);
        let imports = ReferenceImports::for_kind(self.kind, file, self.targets.facts);
        let written = Written::new(self.targets.facts, file);
        self.targets.mark_modules(file, &imports, &mut self.visible, source);
        let has_reached = self.match_rows[row_idx].2;
        if self.kind == EdgeKind::RustUse && has_reached {
            let row = std::mem::take(&mut self.match_rows[row_idx].1);
            self.mark_reached_modules(source, file, &imports, &row);
            self.match_rows[row_idx].1 = row;
        }
        let declarers = &self.targets.declarers;
        let match_row = &self.match_rows[row_idx].1;
        let source_members = declarers.files[source].members;
        for reference in &file.references {
            let exact = imports.exact.contains(reference.as_str());
            let package = file.module.is_none() || reference.contains("::");
            let (called, has_after) = match source_members {
                Some(m) if self.kind == EdgeKind::RustUse && has_reached => (
                    m.method_calls.contains(reference.as_str()),
                    m.has_written_after(reference.as_str()),
                ),
                _ => (false, false),
            };
            for (target, declarer) in declarers.of(reference) {
                if target == source || self.emitted[target] == source {
                    continue;
                }
                let matched = match_row[target];
                let by_name = match matched {
                    NameMatch::Open => exact,
                    NameMatch::Module | NameMatch::Reached => false,
                    NameMatch::Never => continue,
                };
                let other = declarer.file;
                let reachable = match matched {
                    NameMatch::Reached => self.reached_mod[target] == source
                        || (!imports.qualified.is_empty()
                            && other.module.as_deref().is_some_and(|m| imports.qualified.contains(&(m, reference.as_str())))
                            && !module_pinned_elsewhere(written.pins(), other, declarer.stem))
                        || ((called || has_after)
                            && declarer.members.is_some_and(|m| m.has_impl_member(reference.as_str()))
                            && written.impl_proven_with(other, declarer.members, reference, called, has_after)),
                    _ => self.visible[target] == source
                        || (package && same_lang_package(file, other))
                        || other.module.as_deref().is_some_and(|m| imports.matches_reference(m, reference, by_name)),
                };
                if self.allowed(file, other, reference, reachable) {
                    self.emitted[target] = source;
                    edges.push((self.targets.nodes[source].clone(), self.targets.nodes[target].clone(), self.kind));
                }
            }
        }
    }

    fn allowed(
        &self,
        file: &LangFileFacts,
        other: &LangFileFacts,
        reference: &str,
        reachable: bool,
    ) -> bool {
        if self.kind == EdgeKind::GoReference
            && !crate::codebase::lang_frontends::go_packages::visible_from(&file.path, &other.path)
        {
            return false;
        }
        if let Some(allowed) = resolved_target(self.kind, self.targets.facts, file, other, reference) {
            return allowed;
        }
        reachable
            || self.correspondence.is_some_and(|symbols| {
                same_jvm_namespace(file, other, reference, self.kind, symbols)
            })
    }
}
