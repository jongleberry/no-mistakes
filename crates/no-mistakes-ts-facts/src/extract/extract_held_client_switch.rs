use super::{clone_at, reset_at, take_join, union_holds, Exits, Flow, Hold};
use crate::extract::extract_held_client_flow_exits::Exit;
use oxc_ast::ast::{Statement, SwitchStatement};
use oxc_span::GetSpan;

pub(super) fn locals<'a>(stmt: &'a SwitchStatement<'a>) -> Vec<&'a str> {
    stmt.cases
        .iter()
        .flat_map(|case| case.consequent.iter())
        .flat_map(|stmt| match stmt {
            Statement::VariableDeclaration(decl) => decl
                .declarations
                .iter()
                .filter(|_| !decl.kind.is_var())
                .flat_map(|item| item.id.get_binding_identifiers())
                .map(|id| id.name.as_str())
                .collect(),
            Statement::ClassDeclaration(class) => {
                class.id.iter().map(|id| id.name.as_str()).collect()
            }
            Statement::FunctionDeclaration(func) => {
                func.id.iter().map(|id| id.name.as_str()).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

impl Flow<'_> {
    pub(super) fn cover_switch(
        &mut self,
        stmt: &SwitchStatement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let end = stmt.span.end;
        let mut fallthrough = Vec::new();
        let mut paths = Exits::default();
        let mut normal = true;
        for case in &stmt.cases {
            let start = case.span.start;
            let mut entry = clone_at(active, start);
            let consequent_start = case.test.as_ref().map_or(start, |test| test.span().end);
            self.cover_until(&mut entry, consequent_start);
            fallthrough = union_holds(fallthrough, entry, consequent_start);
            normal = self.list(&case.consequent, &mut fallthrough, &mut paths);
        }
        let broke = take_join(&mut fallthrough, &mut paths, Exit::Break(None), end);
        let no_match = stmt.cases.iter().all(|case| case.test.is_some());
        if no_match {
            fallthrough = union_holds(fallthrough, std::mem::take(active), end);
        }
        exits.append(paths, end);
        *active = reset_at(fallthrough, end);
        normal || broke || no_match
    }
}
