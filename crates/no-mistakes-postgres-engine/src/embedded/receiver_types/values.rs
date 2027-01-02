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

    /// Local names bound by value imports from the configured executor module.
    pub(super) fn configured_value_imports<'a>(
        &'a self,
        options: &super::EmbeddedSqlOptions,
    ) -> Vec<&'a str> {
        self.values
            .iter()
            .filter(|(_, ty)| {
                matches!(
                    ty,
                    Type::Import(source, _)
                        if crate::embedded::scoped_bindings::from_configured_module(
                            source,
                            &options.import_specifier,
                        )
                )
            })
            .map(|(name, _)| name.as_str())
            .collect()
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
    pub fn configure_declarations(&mut self, options: &super::EmbeddedSqlOptions) {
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

impl Module {
    /// A driver may publish an executor defined in a dependency. Only follow
    /// explicit forwarding (or a single star), never a same-named sibling.
    pub fn configure_forwarded(
        &mut self,
        options: &super::EmbeddedSqlOptions,
        entry: &std::path::Path,
        target: &std::path::Path,
        resolve: &impl Fn(&str, &std::path::Path) -> Option<std::path::PathBuf>,
        lookup: &impl Fn(&std::path::Path) -> Option<Module>,
    ) {
        for name in &options.executor_type_names {
            if self.exports.get(name) != Some(name)
                || !matches!(self.names.get(name), Some(Type::Object(..)))
            {
                continue;
            }
            let mut at = entry.to_path_buf();
            for _ in 0..16 {
                if at == target {
                    self.executors.insert(name.clone());
                    break;
                }
                let Some(module) = lookup(&at) else { break };
                let source =
                    match module.exports.get(name) {
                        Some(local) => match module.names.get(local) {
                            Some(
                                Type::Import(source, imported) | Type::Executor(source, imported),
                            ) if imported == name => source,
                            _ => break,
                        },
                        None => {
                            let [source] = module.stars.as_slice() else {
                                break;
                            };
                            source
                        }
                    };
                let Some(next) = resolve(source, &at) else {
                    break;
                };
                at = next;
            }
        }
    }
}
