use super::{helpers, HashMap, Program, Scoping, Visit, Visitor, Writes};

pub(super) fn collect_writes<'a>(
    program: &'a Program<'a>,
    scope: &Scoping,
    options: bool,
    mut skip: impl FnMut(&'a oxc_ast::ast::Statement<'a>) -> bool,
) -> Writes {
    let mut visitor = Visitor {
        scope,
        options,
        helpers: helpers::Helpers::default(),
        aliases: HashMap::new(),
        written: Writes::new(),
    };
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
