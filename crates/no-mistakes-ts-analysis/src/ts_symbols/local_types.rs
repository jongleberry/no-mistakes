/// Types declared here or imported beside a local function, and the names
/// that also have a value.
#[derive(Default)]
struct LocalTypes {
    kinds: HashMap<String, ExportKind>,
    functions: Vec<String>,
    type_imports: HashSet<String>,
    value_names: HashSet<String>,
}

impl LocalTypes {
    fn is_only_type(&self, name: &str) -> bool {
        self.kinds.contains_key(name) && !self.value_names.contains(name)
    }

    /// The kind of the type that `export { name }` exports together with a value.
    fn beside_value(&self, name: &str) -> Option<&ExportKind> {
        let kind = self.kinds.get(name)?;
        self.value_names.contains(name).then_some(kind)
    }

    fn add_type(&mut self, id: &BindingIdentifier<'_>, kind: ExportKind) {
        self.kinds.insert(id.name.to_string(), kind);
    }

    fn add_values<'a>(&mut self, ids: impl IntoIterator<Item = &'a BindingIdentifier<'a>>) {
        let names = ids.into_iter().map(|id| id.name.to_string());
        self.value_names.extend(names);
    }

    fn add_function(&mut self, function: &oxc_ast::ast::Function<'_>) {
        self.add_values(&function.id);
        if let Some(id) = function.id.as_ref().filter(|_| function.body.is_some()) {
            self.functions.push(id.name.to_string());
        }
    }

    fn add_declaration(&mut self, declaration: &Declaration<'_>) {
        match declaration {
            Declaration::TSTypeAliasDeclaration(alias) => {
                self.add_type(&alias.id, ExportKind::TypeAlias);
            }
            Declaration::TSInterfaceDeclaration(iface) => {
                self.add_type(&iface.id, ExportKind::Interface);
            }
            Declaration::FunctionDeclaration(func) => self.add_function(func),
            Declaration::ClassDeclaration(cls) => self.add_values(&cls.id),
            Declaration::VariableDeclaration(var) => {
                for decl in &var.declarations {
                    self.add_values(decl.id.get_binding_identifiers());
                }
            }
            Declaration::TSEnumDeclaration(en) => self.add_values([&en.id]),
            Declaration::TSNamespaceDeclaration(ns) => self.add_values([&ns.id]),
            Declaration::TSImportEqualsDeclaration(decl) if !decl.import_kind.is_type() => {
                self.add_values([&decl.id]);
            }
            _ => {}
        }
    }

    fn add_default(&mut self, declaration: &ExportDefaultDeclarationKind<'_>) {
        match declaration {
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(iface) => {
                self.add_type(&iface.id, ExportKind::Interface);
            }
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => self.add_function(func),
            ExportDefaultDeclarationKind::ClassDeclaration(cls) => self.add_values(&cls.id),
            _ => {}
        }
    }

    fn add_import(&mut self, import: &ImportDeclaration<'_>) {
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if import.import_kind.is_type() || named.import_kind.is_type() {
                        self.type_imports.insert(named.local.name.to_string());
                    } else {
                        self.add_values([&named.local]);
                    }
                }
                _ if import.import_kind.is_type() => {}
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    self.add_values([&namespace.local]);
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    self.add_values([&default.local]);
                }
            }
        }
    }
}

fn local_types(program: &Program<'_>) -> LocalTypes {
    let mut types = LocalTypes::default();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => types.add_import(import),
            Statement::ExportDeclaration(export) => types.add_declaration(&export.declaration),
            Statement::ExportDefaultDeclaration(export) => types.add_default(&export.declaration),
            other => {
                if let Some(declaration) = other.as_declaration() {
                    types.add_declaration(declaration);
                }
            }
        }
    }
    // Only a local function supplies the value beside an imported type.
    types
        .functions
        .retain(|name| types.type_imports.contains(name));
    // Match the representation of an explicit `export type { X }` specifier.
    for name in &types.functions {
        types.kinds.insert(name.clone(), ExportKind::Const);
    }
    types
}
