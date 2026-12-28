use super::{ast, bound, HashSet, Writes};

impl Writes {
    pub(super) fn property(&mut self, path: Option<String>) {
        if let Some(path) = path {
            if path == "String.raw" || path == "String.*" {
                self.write("String");
            }
            if self.members {
                if let Some(original) = self.module_path(&path) {
                    self.names.insert(original);
                }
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
        self.scopes.push(names.into());
    }
}

pub(super) struct Scope {
    pub(super) names: HashSet<String>,
    aliases: std::collections::HashMap<String, String>,
}

impl From<HashSet<String>> for Scope {
    fn from(names: HashSet<String>) -> Self {
        Self {
            names,
            aliases: Default::default(),
        }
    }
}

impl Writes {
    // Resolve while the initializer's lexical scopes are active. An inner
    // binding of the same name must not inherit the outer alias.
    fn module_path(&self, path: &str) -> Option<String> {
        let root = path.split('.').next()?;
        for (index, scope) in self.scopes.iter().enumerate().rev() {
            if let Some(original) = scope.aliases.get(root) {
                return Some(format!("{original}{}", &path[root.len()..]));
            }
            if index != 0 && scope.names.contains(root) {
                return None;
            }
        }
        Some(path.to_owned())
    }

    pub(super) fn alias(&mut self, declaration: &ast::VariableDeclarator<'_>) {
        let Some(init) = &declaration.init else {
            return;
        };
        let path = match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(init) {
            ast::Expression::Identifier(root) => root.name.to_string(),
            other => {
                let Some(path) = super::super::raw::expression(other) else {
                    return;
                };
                path
            }
        };
        if let Some(original) = self.module_path(&path) {
            self.bind_alias(&declaration.id, original);
        }
    }

    fn bind_alias(&mut self, pattern: &ast::BindingPattern<'_>, original: String) {
        match pattern {
            ast::BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    if let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key) {
                        self.bind_alias(&property.value, format!("{original}.{key}"));
                    }
                }
            }
            ast::BindingPattern::BindingIdentifier(id) => {
                if let Some(scope) = self
                    .scopes
                    .iter_mut()
                    .rev()
                    .find(|s| s.names.contains(id.name.as_str()))
                {
                    scope.aliases.insert(id.name.to_string(), original);
                }
            }
            _ => {}
        }
    }
}
