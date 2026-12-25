/// The types that a file declares, and which of their names also have a value.
struct LocalTypes {
    kinds: HashMap<String, ExportKind>,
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
}

fn local_types(program: &Program<'_>) -> LocalTypes {
    let mut type_names = HashMap::new();
    let mut value_names = HashSet::new();
    for stmt in &program.body {
        match stmt {
            Statement::TSTypeAliasDeclaration(decl) => {
                type_names.insert(decl.id.name.as_str().to_string(), ExportKind::TypeAlias);
            }
            Statement::TSInterfaceDeclaration(decl) => {
                type_names.insert(decl.id.name.as_str().to_string(), ExportKind::Interface);
            }
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    value_names.insert(id.name.as_str().to_string());
                }
            }
            Statement::ClassDeclaration(cls) => {
                if let Some(id) = &cls.id {
                    value_names.insert(id.name.as_str().to_string());
                }
            }
            Statement::VariableDeclaration(var) => {
                for decl in &var.declarations {
                    collect_pattern_names(&decl.id, &mut value_names);
                }
            }
            Statement::TSEnumDeclaration(en) => {
                value_names.insert(en.id.name.as_str().to_string());
            }
            Statement::TSNamespaceDeclaration(ns) => {
                value_names.insert(ns.id.name.as_str().to_string());
            }
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                collect_value_import_names(import, &mut value_names);
            }
            Statement::TSImportEqualsDeclaration(decl) if !decl.import_kind.is_type() => {
                value_names.insert(decl.id.name.as_str().to_string());
            }
            Statement::ExportDeclaration(export) => {
                collect_exported_decl_names(&export.declaration, &mut type_names, &mut value_names);
            }
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(iface) => {
                    type_names.insert(iface.id.name.as_str().to_string(), ExportKind::Interface);
                }
                ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
                    if let Some(id) = &func.id {
                        value_names.insert(id.name.as_str().to_string());
                    }
                }
                ExportDefaultDeclarationKind::ClassDeclaration(cls) => {
                    if let Some(id) = &cls.id {
                        value_names.insert(id.name.as_str().to_string());
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    LocalTypes {
        kinds: type_names,
        value_names,
    }
}

fn collect_exported_decl_names(
    decl: &Declaration<'_>,
    type_names: &mut HashMap<String, ExportKind>,
    value_names: &mut HashSet<String>,
) {
    match decl {
        Declaration::TSTypeAliasDeclaration(ta) => {
            type_names.insert(ta.id.name.as_str().to_string(), ExportKind::TypeAlias);
        }
        Declaration::TSInterfaceDeclaration(iface) => {
            type_names.insert(iface.id.name.as_str().to_string(), ExportKind::Interface);
        }
        Declaration::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                value_names.insert(id.name.as_str().to_string());
            }
        }
        Declaration::ClassDeclaration(cls) => {
            if let Some(id) = &cls.id {
                value_names.insert(id.name.as_str().to_string());
            }
        }
        Declaration::VariableDeclaration(var) => {
            for decl in &var.declarations {
                collect_pattern_names(&decl.id, value_names);
            }
        }
        Declaration::TSEnumDeclaration(en) => {
            value_names.insert(en.id.name.as_str().to_string());
        }
        Declaration::TSNamespaceDeclaration(ns) => {
            value_names.insert(ns.id.name.as_str().to_string());
        }
        Declaration::TSImportEqualsDeclaration(decl) if !decl.import_kind.is_type() => {
            value_names.insert(decl.id.name.as_str().to_string());
        }
        _ => {}
    }
}

fn collect_value_import_names(import: &ImportDeclaration<'_>, value_names: &mut HashSet<String>) {
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for spec in specifiers {
        match spec {
            ImportDeclarationSpecifier::ImportSpecifier(s) if !s.import_kind.is_type() => {
                value_names.insert(s.local.name.as_str().to_string());
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                value_names.insert(s.local.name.as_str().to_string());
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                value_names.insert(s.local.name.as_str().to_string());
            }
            _ => {}
        }
    }
}

fn collect_pattern_names(pat: &BindingPattern<'_>, value_names: &mut HashSet<String>) {
    match pat {
        BindingPattern::BindingIdentifier(id) => {
            value_names.insert(id.name.as_str().to_string());
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_pattern_names(&prop.value, value_names);
            }
            if let Some(rest) = &obj.rest {
                collect_pattern_names(&rest.argument, value_names);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                collect_pattern_names(elem, value_names);
            }
            if let Some(rest) = &arr.rest {
                collect_pattern_names(&rest.argument, value_names);
            }
        }
        BindingPattern::AssignmentPattern(ap) => {
            collect_pattern_names(&ap.left, value_names);
        }
    }
}
