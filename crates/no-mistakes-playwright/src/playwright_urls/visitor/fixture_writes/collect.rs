use super::{helpers, HashMap, HashSet, Program, Scoping, SymbolId, Visit, Visitor, Writes};

// The fixture binding stays stable when code replaces its page property.
// Collect writes before crediting visits, including through a local alias.
pub(in super::super) fn collect(program: &Program<'_>, scope: &Scoping) -> Writes {
    collect_writes(program, scope, false, |_| false)
}

pub fn option_writes<'a>(
    program: &'a Program<'a>,
    scope: &Scoping,
    skip: impl FnMut(&'a oxc_ast::ast::Statement<'a>) -> bool,
) -> HashSet<SymbolId> {
    collect_writes(program, scope, true, skip)
}

impl Visitor<'_> {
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
) -> Writes {
    let mut visitor = Visitor {
        scope,
        options,
        keys: no_mistakes_ts_facts::fx::fx_map(),
        helpers: helpers::Helpers::default(),
        aliases: HashMap::new(),
        written: Writes::new(),
    };
    visitor.declare_keys(&program.body);
    for statement in &program.body {
        if !skip(statement) {
            visitor.visit_statement(statement);
        }
    }
    visitor
        .helpers
        .connect(&mut visitor.aliases, &mut visitor.written);
    let mut pending: Vec<_> = visitor.written.iter().copied().collect();
    while let Some(id) = pending.pop() {
        for &parent in visitor.aliases.get(&id).into_iter().flatten() {
            if visitor.written.insert(parent) {
                pending.push(parent);
            }
        }
    }
    visitor.written
}
