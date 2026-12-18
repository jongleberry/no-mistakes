use super::{types, Module, Type};
use oxc_ast::ast::{BindingPattern, Declaration, VariableDeclarationKind};

impl Module {
    // A value export cannot confer type identity on a private interface.
    pub(super) fn value_declaration(&mut self, declaration: &Declaration<'_>, exported: bool) {
        match declaration {
            Declaration::FunctionDeclaration(f) => {
                let Some(id) = &f.id else { return };
                let ty = types::signature(f, self.values.contains_key(id.name.as_str()));
                self.value(id.name.as_str(), ty, exported);
            }
            Declaration::VariableDeclaration(vars)
                if vars.kind == VariableDeclarationKind::Const =>
            {
                for item in &vars.declarations {
                    if let (BindingPattern::BindingIdentifier(id), Some(ty)) =
                        (&item.id, &item.type_annotation)
                    {
                        self.value(
                            id.name.as_str(),
                            types::annotation(&ty.type_annotation),
                            exported,
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn value(&mut self, name: &str, ty: Type, exported: bool) {
        self.values.insert(name.to_string(), ty);
        if exported {
            self.value_exports
                .insert(name.to_string(), name.to_string());
        }
    }
}

impl Module {
    /// At the configured entry the public name defines the executor contract,
    /// including re-exports reached through a tsconfig path alias.
    pub fn configure_exports(&mut self, options: &super::EmbeddedSqlOptions) {
        self.executors.clear();
        self.executors.extend(
            options
                .executor_type_names
                .iter()
                .filter_map(|name| self.exports.get(name).cloned()),
        );
    }

    /// Other workspace declarations retain the identity of the local type.
    /// A public alias cannot turn a foreign re-export into a local declaration.
    pub(super) fn configure_declarations(&mut self, options: &super::EmbeddedSqlOptions) {
        for local in self.exports.values() {
            if options.executor_type_names.contains(local)
                && self
                    .names
                    .get(local)
                    .is_some_and(|ty| !matches!(ty, Type::Import(..) | Type::Executor(..)))
            {
                self.executors.insert(local.clone());
            }
        }
    }
}
