use super::types::{annotation, class_object, merge_fields, object};
use super::{EmbeddedSqlOptions, Module, Parameters, Type};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::ast::{
    Declaration, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement, TSType,
    TSTypeName,
};

impl Parameters {
    /// A parameter other bindings can derive a type from by its name.
    pub(crate) fn named_parameter(
        &mut self,
        name: &str,
        start: u32,
        ty: &TSType<'_>,
        optional: bool,
    ) {
        let mut ty = annotation(ty);
        if optional {
            ty = Type::Optional(Box::new(ty));
        }
        self.annotations.insert(start, ty.clone());
        self.derived.declare(name, ty);
    }

    pub(crate) fn finish(&mut self, program: &Program<'_>, options: &EmbeddedSqlOptions) {
        std::sync::Arc::make_mut(&mut self.module).collect(program, options);
        let configured = self.module.configured_value_imports(options);
        self.annotations
            .extend(self.derived.resolve(|name| configured.contains(&name)));
        for (start, ty) in &mut self.annotations {
            shadow(ty, *start, &self.shadows);
        }
    }
}

pub(super) fn shadow(ty: &mut Type, start: u32, shadows: &[(String, oxc_span::Span)]) {
    let hidden = |name: &str| {
        shadows
            .iter()
            .any(|(key, span)| key == name && span.start <= start && start < span.end)
    };
    match ty {
        Type::Name(name) | Type::Applied(name) if hidden(name) => {
            *ty = Type::Generic("generic or shadowed type");
        }
        Type::Readonly(_) if hidden("Readonly") => {
            *ty = Type::Generic("shadowed Readonly");
        }
        Type::Union(types) | Type::Intersection(types) => {
            types.iter_mut().for_each(|ty| shadow(ty, start, shadows));
        }
        Type::Readonly(inner)
        | Type::Project(inner, _)
        | Type::Promise(inner)
        | Type::Optional(inner)
        | Type::Call(inner, ..) => {
            shadow(inner, start, shadows);
        }
        Type::Object(fields, ..) => fields
            .values_mut()
            .for_each(|ty| shadow(ty, start, shadows)),
        _ => {}
    }
}

fn imported(source: &str, name: String, options: &EmbeddedSqlOptions) -> Type {
    if crate::embedded::scoped_bindings::from_configured_module(source, &options.import_specifier)
        && options.executor_type_names.contains(&name)
    {
        Type::Executor(source.to_string(), name)
    } else {
        Type::Import(source.to_string(), name)
    }
}

impl Module {
    /// The declared types of a file read only as a declaration, such as a
    /// workspace package's `dist/*.d.mts`.
    pub fn from_program(
        program: &Program<'_>,
        options: &EmbeddedSqlOptions,
        configured_package: bool,
    ) -> Module {
        let mut module = Module::default();
        module.collect(program, options);
        if configured_package {
            module.configure_declarations(options);
        }
        module
    }

    fn collect(&mut self, program: &Program<'_>, options: &EmbeddedSqlOptions) {
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    let source = js_literal(&import.source);
                    for item in import.specifiers.iter().flatten() {
                        let ImportDeclarationSpecifier::ImportSpecifier(spec) = item else {
                            continue;
                        };
                        let name = module_export_name(&spec.imported).to_string();
                        let ty = imported(&source, name, options);
                        if import.import_kind == ImportOrExportKind::Value
                            && spec.import_kind == ImportOrExportKind::Value
                        {
                            self.values.insert(spec.local.name.to_string(), ty.clone());
                        }
                        self.names.insert(spec.local.name.to_string(), ty);
                    }
                }
                Statement::ExportDeclaration(export) => self.declaration(&export.declaration, true),
                Statement::ExportNamedDeclaration(export) => {
                    for spec in &export.specifiers {
                        if export.export_kind == ImportOrExportKind::Value
                            && spec.export_kind == ImportOrExportKind::Value
                        {
                            self.value_exports.insert(
                                module_export_name(&spec.exported).to_string(),
                                module_export_name(&spec.local).to_string(),
                            );
                        }
                        self.exports.insert(
                            module_export_name(&spec.exported).to_string(),
                            module_export_name(&spec.local).to_string(),
                        );
                    }
                }
                Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                    if export.export_kind == ImportOrExportKind::Value {
                        self.value_stars
                            .push(js_literal(&export.source).to_string());
                    }
                    self.stars.push(js_literal(&export.source).to_string());
                }
                Statement::ExportFromDeclaration(export) => {
                    for spec in &export.specifiers {
                        let name = module_export_name(&spec.exported).to_string();
                        let local = module_export_name(&spec.local).to_string();
                        let key = format!("\0{name}");
                        let ty = imported(&js_literal(&export.source), local, options);
                        if export.export_kind == ImportOrExportKind::Value
                            && spec.export_kind == ImportOrExportKind::Value
                        {
                            self.values.insert(key.clone(), ty.clone());
                            self.value_exports.insert(name.clone(), key.clone());
                        }
                        self.names.insert(key.clone(), ty);
                        self.exports.insert(name, key);
                    }
                }
                _ => {
                    if let Some(declaration) = statement.as_declaration() {
                        self.declaration(declaration, false);
                    }
                }
            }
        }
    }

    fn declaration(&mut self, declaration: &Declaration<'_>, exported: bool) {
        self.value_declaration(declaration, exported);
        let (name, ty) = match declaration {
            Declaration::TSTypeAliasDeclaration(alias) if alias.type_parameters.is_none() => {
                (&alias.id.name, annotation(&alias.type_annotation))
            }
            Declaration::TSInterfaceDeclaration(interface)
                if interface.type_parameters.is_none() =>
            {
                let mut ty = object(&interface.body.body);
                if let Type::Object(fields, indexed, bases, callable) = &mut ty {
                    if let Some(Type::Object(previous, index, parents, calls)) =
                        self.names.remove(interface.id.name.as_str())
                    {
                        merge_fields(fields, previous);
                        *indexed |= index;
                        *callable |= calls;
                        bases.extend(parents);
                    }
                    for base in &interface.extends {
                        if let TSTypeName::IdentifierReference(id) = &base.type_name {
                            if base.type_arguments.is_none() {
                                bases.push(Type::Name(id.name.to_string()));
                            }
                        }
                    }
                }
                (&interface.id.name, ty)
            }
            Declaration::ClassDeclaration(class)
                if class.type_parameters.is_none() && class.id.is_some() =>
            {
                (
                    &class.id.as_ref().expect("checked").name,
                    class_object(class),
                )
            }
            _ => return,
        };
        self.names.insert(name.to_string(), ty);
        if exported {
            self.exports.insert(name.to_string(), name.to_string());
        }
    }
}
