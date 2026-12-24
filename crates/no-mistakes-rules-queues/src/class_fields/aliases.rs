//! Variables that copy an import, in any scope.
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{Expression, Program, VariableDeclarator};
use oxc_ast_visit::{walk, Visit};

/// Every name that may stand for one of `imports`. Scopes are ignored: a name
/// too many only costs an index lookup, and the lookup decides.
pub(super) fn import_aliases(
    program: &Program<'_>,
    imports: &FxHashSet<String>,
) -> FxHashSet<String> {
    let mut found = FxHashSet::default();
    if imports.is_empty() {
        return found;
    }
    let mut copies = Copies::default();
    copies.visit_program(program);
    // A copy can be declared above the one it copies, so repeat until stable.
    loop {
        let before = found.len();
        for (name, init) in &copies.pairs {
            if imports.contains(init) || found.contains(init) {
                found.insert(name.clone());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// `(name, copied name)` for each `const name = copied`.
#[derive(Default)]
struct Copies {
    pairs: Vec<(String, String)>,
}

impl<'a> Visit<'a> for Copies {
    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let (Some(id), Some(init)) = (declarator.id.get_binding_identifier(), &declarator.init) {
            if let Expression::Identifier(init) = init.get_inner_expression() {
                self.pairs
                    .push((id.name.to_string(), init.name.to_string()));
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }
}
