use super::{ast, bound, HashSet, Writes};

impl Writes {
    pub(super) fn property(&mut self, path: Option<String>) {
        if let Some(path) = path {
            if path == "String.raw" || path == "String.*" {
                self.write("String");
            }
            if self.members {
                self.write(&path);
            }
        }
    }
    pub(super) fn loop_scope(&mut self, declaration: Option<&ast::VariableDeclaration<'_>>) {
        let mut names = HashSet::new();
        if let Some(value) =
            declaration.filter(|value| value.kind != ast::VariableDeclarationKind::Var)
        {
            for value in &value.declarations {
                bound(&value.id, &mut names);
            }
        }
        self.scopes.push(names);
    }
}
