// Resolve declaration paths and intern endpoints once. Common identifiers can
// occur in thousands of files, so even one path lookup per match is expensive.
struct ReferenceTargets<'a> {
    facts: &'a LangFactMap,
    files: Vec<&'a LangFileFacts>,
    crate_bound: Vec<bool>,
    nodes: Vec<NodeId>,
    declarations: crate::fx::FxHashMap<&'a str, Vec<usize>>,
    modules: crate::fx::FxHashMap<&'a str, Vec<usize>>,
    stems: crate::fx::FxHashMap<Option<&'a str>, Vec<usize>>,
}

impl<'a> ReferenceTargets<'a> {
    fn new(facts: &'a LangFactMap, interner: &PathInterner, kind: EdgeKind) -> Self {
        let mut index = Self {
            facts,
            files: Vec::new(),
            crate_bound: Vec::new(),
            nodes: Vec::new(),
            declarations: crate::fx::fx_map(),
            modules: crate::fx::fx_map(),
            stems: crate::fx::fx_map(),
        };
        let mut ids = crate::fx::fx_map();
        for (id, (path, file)) in facts.files.iter().enumerate() {
            ids.insert(path, id);
            index.files.push(file);
            index.crate_bound.push(crate_bound(kind, facts, file));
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
        for (name, paths) in &facts.declarations {
            let targets = paths
                .iter()
                .filter_map(|path| ids.get(path).copied())
                .collect();
            index.declarations.insert(name, targets);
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
        let file = self.targets.files[source];
        let imports = ReferenceImports::for_kind(self.kind, file, self.targets.facts);
        self.targets
            .mark_modules(file, &imports, &mut self.visible, source);
        let reach = closure_of(self.targets.facts, file);
        let reached = reached_modules(self.targets.facts, file);
        let pins = module_pins(self.targets.facts, file);
        for reference in &file.references {
            let Some(targets) = self.targets.declarations.get(reference.as_str()) else {
                continue;
            };
            let exact = imports.exact.contains(reference.as_str());
            let package = file.module.is_none() || reference.contains("::");
            for &target in targets {
                if target == source || self.emitted[target] == source {
                    continue;
                }
                let other = self.targets.files[target];
                let bound = self.targets.crate_bound[source] && self.targets.crate_bound[target];
                let matched = name_match(bound, reach, file, other);
                let Some(by_name) = (match matched {
                    NameMatch::Open => Some(exact),
                    NameMatch::Module | NameMatch::Reached => Some(false),
                    NameMatch::Never => None,
                }) else {
                    continue;
                };
                let stem_visible = self.visible[target] == source
                    || (package && same_lang_package(file, other))
                    || other.module.as_deref().is_some_and(|module| {
                        imports.matches_reference(module, reference, by_name)
                    });
                // A placed module name must not match a different package.
                // An unplaced name still reaches the dependency closure.
                let reachable = match matched {
                    NameMatch::Reached => {
                        module_reached(&reached, other)
                            || (stem_visible && !module_pinned_elsewhere(&pins, other))
                    }
                    _ => stem_visible,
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
