// Resolve declaration paths and intern endpoints once. Common identifiers can
// occur in thousands of files, so even one path lookup per match is expensive.
struct ReferenceTargets<'a> {
    facts: &'a LangFactMap,
    declarers: Declarers<'a>,
    nodes: Vec<NodeId>,
    modules: crate::fx::FxHashMap<&'a str, Vec<usize>>,
    stems: crate::fx::FxHashMap<Option<&'a str>, Vec<usize>>,
}

impl<'a> ReferenceTargets<'a> {
    fn new(facts: &'a LangFactMap, interner: &PathInterner, kind: EdgeKind) -> Self {
        let mut index = Self {
            facts,
            declarers: Declarers::new(facts, kind),
            nodes: Vec::new(),
            modules: crate::fx::fx_map(),
            stems: crate::fx::fx_map(),
        };
        // The declarers are in this order too, so one number names a file in both.
        for (id, (path, file)) in facts.files.iter().enumerate() {
            index.nodes.push(NodeId::file_in(interner, path));
            if let Some(module) = file.module.as_deref() {
                index.modules.entry(module).or_default().push(id);
                index
                    .stems
                    .entry(reference_stem(module))
                    .or_default()
                    .push(id);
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

struct ReferenceEmitter<'a> {
    targets: ReferenceTargets<'a>,
    // Source ordinals mark membership without clearing a file-sized array per source.
    visible: Vec<usize>,
    emitted: Vec<usize>,
    kind: EdgeKind,
    correspondence: Option<&'a crate::codebase::lang_frontends::CorrespondenceFacts>,
}

impl ReferenceEmitter<'_> {
    fn emit(&mut self, source: usize, edges: &mut Vec<Edge>) {
        let declarers = &self.targets.declarers;
        let file = declarers.files[source].file;
        let imports = ReferenceImports::for_kind(self.kind, file, self.targets.facts);
        self.targets
            .mark_modules(file, &imports, &mut self.visible, source);
        let written = Written::new(self.targets.facts, file);
        for reference in &file.references {
            let exact = imports.exact.contains(reference.as_str());
            let package = file.module.is_none() || reference.contains("::");
            for (target, declarer) in declarers.of(reference) {
                if target == source || self.emitted[target] == source {
                    continue;
                }
                let other = declarer.file;
                let from = declarers.files[source].packages.as_deref();
                let to = declarer.packages.as_deref();
                let matched = name_match(self.targets.facts, from, to);
                let by_name = match matched {
                    NameMatch::Open => exact,
                    NameMatch::Module | NameMatch::Reached => false,
                    NameMatch::Never => continue,
                };
                let reachable = match matched {
                    NameMatch::Reached => {
                        written.links(other, declarer.members, &imports, reference)
                    }
                    _ => {
                        self.visible[target] == source
                            || (package && same_lang_package(file, other))
                            || other.module.as_deref().is_some_and(|module| {
                                imports.matches_reference(module, reference, by_name)
                            })
                    }
                };
                if self.allowed(file, other, reference, reachable) {
                    self.emitted[target] = source;
                    edges.push((
                        self.targets.nodes[source].clone(),
                        self.targets.nodes[target].clone(),
                        self.kind,
                    ));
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
        reachable
            || self.correspondence.is_some_and(|symbols| {
                same_jvm_namespace(file, other, reference, self.kind, symbols)
            })
    }
}
