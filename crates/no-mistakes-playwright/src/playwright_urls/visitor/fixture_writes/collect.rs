use super::{helpers, HashMap, HashSet, Program, Scoping, SymbolId, Visit, Visitor, Writes};

// The fixture binding stays stable when code replaces its page property.
// Collect writes before crediting visits, including through a local alias.
pub(in super::super) fn collect(program: &Program<'_>, scope: &Scoping) -> Writes {
    collect_writes(program, scope, false, |_| false).0
}

pub fn option_writes<'a>(
    program: &'a Program<'a>,
    scope: &Scoping,
    skip: impl FnMut(&'a oxc_ast::ast::Statement<'a>) -> bool,
) -> Vec<(SymbolId, bool)> {
    let (page, bases) = collect_writes(program, scope, true, skip);
    bases
        .difference(&page)
        .map(|&id| (id, false))
        .chain(page.iter().map(|&id| (id, true)))
        .collect()
}

impl Visitor<'_> {
    pub(super) fn record_target(&mut self, target: &oxc_ast::ast::Expression<'_>, base_only: bool) {
        self.record_member_path(target);
        let sources = self.sources(target);
        if base_only {
            // Keep URL writes on the same alias and field paths as other writes,
            // without seeding a possible page replacement on the object itself.
            for id in sources {
                self.helpers.fields.seed_base(id);
                self.base_writes.insert(id);
            }
        } else {
            self.written.extend(sources);
        }
    }

    pub(super) fn tracks(&self, key: &str) -> bool {
        if self.options {
            crate::playwright_urls::overrides_project_page(key)
        } else {
            key == "page"
        }
    }

    pub(super) fn declare_keys(&mut self, statements: &[oxc_ast::ast::Statement<'_>]) {
        if self.options {
            super::super::computed::keys::declare(&mut self.keys, statements, self.scope);
        }
    }
}

fn collect_writes<'a>(
    program: &'a Program<'a>,
    scope: &Scoping,
    options: bool,
    mut skip: impl FnMut(&'a oxc_ast::ast::Statement<'a>) -> bool,
) -> (Writes, Writes) {
    let mut visitor = Visitor {
        scope,
        options,
        keys: no_mistakes_ts_facts::fx::fx_map(),
        mergers: merge_test_symbols(program),
        helpers: helpers::Helpers::default(),
        aliases: HashMap::new(),
        written: Writes::new(),
        base_writes: Writes::new(),
    };
    visitor.declare_keys(&program.body);
    for statement in &program.body {
        if !skip(statement) {
            visitor.visit_statement(statement);
        }
    }
    visitor
        .helpers
        .connect(&mut visitor.aliases, &mut visitor.written, options);
    propagate(&visitor.aliases, &mut visitor.written);
    propagate(&visitor.aliases, &mut visitor.base_writes);
    (visitor.written, visitor.base_writes)
}

fn propagate(aliases: &HashMap<SymbolId, Vec<SymbolId>>, writes: &mut Writes) {
    let mut pending: Vec<_> = writes.iter().copied().collect();
    while let Some(id) = pending.pop() {
        for &parent in aliases.get(&id).into_iter().flatten() {
            if writes.insert(parent) {
                pending.push(parent);
            }
        }
    }
}

fn merge_test_symbols(program: &Program<'_>) -> HashSet<SymbolId> {
    let mut result = HashSet::new();
    for statement in &program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if !matches!(
            import.source.value.as_str(),
            Some("@playwright/test" | "playwright/test")
        ) {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            if let oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier
            {
                if specifier.imported.name() == "mergeTests" {
                    result.extend(specifier.local.symbol_id.get());
                }
            }
        }
    }
    result
}
