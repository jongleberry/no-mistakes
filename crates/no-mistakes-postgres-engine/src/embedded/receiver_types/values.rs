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
    /// Only local type declarations confer identity here. A barrel must follow
    /// the re-export to its owner before it can claim executor provenance.
    pub fn configure_exports(&mut self, options: &super::EmbeddedSqlOptions) {
        for name in &options.executor_type_names {
            let Some(local) = self.exports.get(name) else {
                continue;
            };
            if self
                .names
                .get(local)
                .is_some_and(|ty| !matches!(ty, Type::Import(..) | Type::Executor(..)))
            {
                self.executors.insert(local.clone());
            }
        }
    }
}
