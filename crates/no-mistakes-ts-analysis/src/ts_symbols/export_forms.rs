/// Names that migration runners (knex, Sequelize, db-migrate, node-pg-migrate)
/// read from a migration module. They count only beside both `up` and `down`.
const MIGRATION_NAMES: [&str; 6] = ["up", "down", "config", "setup", "shorthands", "_meta"];

/// What an export publishes when it is more than a declaration in its own file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportForm {
    /// The unchanged binding of `FileSymbols::imports[index]`.
    Import(usize),
    /// A CommonJS name that the tool which loads the module chose: a key of a
    /// settings object or an entry point of a migration.
    ToolKey,
}

enum CjsValue {
    /// The plain identifier that was assigned.
    Binding(String),
    ToolKey,
}

fn cjs_binding_value(value: &Expression<'_>) -> Option<CjsValue> {
    match value.get_inner_expression() {
        Expression::Identifier(id) => Some(CjsValue::Binding(id.name.to_string())),
        _ => None,
    }
}

/// `module.exports = { … }` with a written-out data value is a settings object,
/// like `export default { … }`. An object of only functions is an API.
fn is_settings_object(object: &oxc_ast::ast::ObjectExpression<'_>) -> bool {
    object.properties.iter().any(|property| {
        matches!(
            property,
            ObjectPropertyKind::ObjectProperty(property) if matches!(
                property.value.get_inner_expression(),
                Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
                    | Expression::NullLiteral(_)
                    | Expression::BigIntLiteral(_)
                    | Expression::RegExpLiteral(_)
                    | Expression::TemplateLiteral(_)
                    | Expression::ArrayExpression(_)
                    | Expression::ObjectExpression(_)
            )
        )
    })
}

fn export_forms(
    program: &Program<'_>,
    symbols: &FileSymbols,
    cjs: &CjsExportState,
) -> HashMap<usize, ExportForm> {
    let bindings = ImportBindings { program, imports: &symbols.imports, rewritten: OnceCell::new() };
    let mut forms = HashMap::new();
    if !symbols.imports.is_empty() {
        let published = published_locals(program);
        for (index, export) in symbols.exports.iter().enumerate() {
            let name = match export.kind {
                ExportKind::Default => "default",
                ExportKind::Const => export.name.as_str(),
                _ => continue,
            };
            let import = published.get(name).and_then(|local| bindings.unchanged(local));
            forms.extend(import.map(|import| (index, ExportForm::Import(import))));
        }
    }
    let exports_name = |name: &str| cjs.exports.iter().any(|export| export.name == name);
    let migration = exports_name("up") && exports_name("down");
    for (offset, export) in cjs.exports.iter().enumerate() {
        let form = match cjs.values.get(&export.name) {
            _ if migration && MIGRATION_NAMES.contains(&export.name.as_str()) => {
                Some(ExportForm::ToolKey)
            }
            Some(CjsValue::ToolKey) => Some(ExportForm::ToolKey),
            Some(CjsValue::Binding(local)) if !cjs.overwritten => {
                bindings.unchanged(local).map(ExportForm::Import)
            }
            _ => None,
        };
        forms.extend(form.map(|form| (symbols.exports.len() + offset, form)));
    }
    forms
}

/// Maps each name of `export { local as name }` and `export default local`.
fn published_locals(program: &Program<'_>) -> HashMap<String, String> {
    let mut published = HashMap::new();
    for stmt in &program.body {
        match stmt {
            Statement::ExportNamedDeclaration(export) => {
                published.extend(export.specifiers.iter().map(|spec| {
                    (
                        no_mistakes_ts_facts::ast::module_export_name(&spec.exported).into_owned(),
                        no_mistakes_ts_facts::ast::module_export_name(&spec.local).into_owned(),
                    )
                }));
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::Identifier(id) = &export.declaration {
                    published.insert("default".to_string(), id.name.to_string());
                }
            }
            _ => {}
        }
    }
    published
}

struct ImportBindings<'p, 'a> {
    program: &'p Program<'a>,
    imports: &'p [NamedImport],
    rewritten: OnceCell<HashSet<String>>,
}

impl ImportBindings<'_, '_> {
    /// The import that `local` still holds when the module has run. `None` for
    /// a local value, and for a binding that may hold something else.
    fn unchanged(&self, local: &str) -> Option<usize> {
        let mut candidates =
            self.imports.iter().enumerate().filter(|(_, import)| import.local == local);
        let (index, import) = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        let unchanged = if import.is_require {
            self.holds_required_value(local)
        } else {
            // `import type { Foo }` can stand beside a local `const Foo`.
            !(import.is_type_only && self.declares(local))
        };
        unchanged.then_some(index)
    }

    fn declares(&self, local: &str) -> bool {
        self.program.body.iter().any(|stmt| {
            let declaration = match stmt {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                _ => stmt.as_declaration(),
            };
            match declaration {
                Some(Declaration::VariableDeclaration(var)) => var.declarations.iter().any(|decl| {
                    decl.id.get_binding_identifiers().iter().any(|id| id.name == local)
                }),
                Some(declaration) => declaration.id().is_some_and(|id| id.name == local),
                None => false,
            }
        })
    }

    fn holds_required_value(&self, local: &str) -> bool {
        self.program.body.iter().any(|stmt| match stmt {
            Statement::TSImportEqualsDeclaration(decl) => decl.id.name == local,
            Statement::ExportDeclaration(export) => matches!(
                &export.declaration,
                Declaration::TSImportEqualsDeclaration(decl) if decl.id.name == local
            ),
            Statement::VariableDeclaration(var) => {
                var.declarations.iter().any(|decl| binds_required_value(&decl.id, local))
                    && !(matches!(var.kind, VariableDeclarationKind::Var | VariableDeclarationKind::Let)
                        && self.rewritten().contains(local))
            }
            _ => false,
        })
    }

    fn rewritten(&self) -> &HashSet<String> {
        self.rewritten.get_or_init(|| {
            let mut writes = BindingWrites::default();
            writes.visit_program(self.program);
            writes.rewritten
        })
    }
}

/// A default (`{ parse = fallback }`) or a rest object is a new value.
fn binds_required_value(pattern: &BindingPattern<'_>, local: &str) -> bool {
    let is_local = |pattern: &BindingPattern<'_>| {
        matches!(pattern, BindingPattern::BindingIdentifier(id) if id.name == local)
    };
    match pattern {
        BindingPattern::ObjectPattern(object) => {
            object.properties.iter().any(|property| is_local(&property.value))
        }
        _ => is_local(pattern),
    }
}

/// Names that are assigned, or declared by more than one `var`, in any scope.
#[derive(Default)]
struct BindingWrites {
    declared: HashSet<String>,
    rewritten: HashSet<String>,
}

include!("export_form_writes.rs");
