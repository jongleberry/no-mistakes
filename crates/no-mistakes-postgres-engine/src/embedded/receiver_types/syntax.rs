use super::{EmbeddedSqlOptions, Module, Parameters, Type};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name, property_key_name};
use oxc_ast::ast::{
    Declaration, ImportDeclarationSpecifier, Program, Statement, TSSignature, TSType, TSTypeName,
};

impl Parameters {
    pub(crate) fn parameter(&mut self, start: u32, ty: &TSType<'_>) {
        self.annotations.insert(start, annotation(ty));
    }

    pub(crate) fn finish(&mut self, program: &Program<'_>, options: &EmbeddedSqlOptions) {
        self.module.collect(program, options);
        for (start, ty) in &mut self.annotations {
            shadow(ty, *start, &self.shadows);
        }
    }
}

fn shadow(ty: &mut Type, start: u32, shadows: &[(String, oxc_span::Span)]) {
    match ty {
        Type::Name(name)
            if shadows
                .iter()
                .any(|(key, span)| key == name && span.start <= start && start < span.end) =>
        {
            *ty = Type::Generic("generic or shadowed type")
        }
        Type::Union(types) => types.iter_mut().for_each(|ty| shadow(ty, start, shadows)),
        Type::Object(fields, _, _) => fields
            .values_mut()
            .for_each(|ty| shadow(ty, start, shadows)),
        _ => {}
    }
}

fn imported(source: &str, name: String, options: &EmbeddedSqlOptions) -> Type {
    if crate::embedded::scoped_bindings::from_configured_module(source, &options.import_specifier)
        && options.executor_type_names.contains(&name)
    {
        Type::Executor
    } else {
        Type::Import(source.to_string(), name)
    }
}

impl Module {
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
                        self.names.insert(spec.local.name.to_string(), ty);
                    }
                }
                Statement::ExportDeclaration(export) => self.declaration(&export.declaration, true),
                Statement::ExportNamedDeclaration(export) => {
                    for spec in &export.specifiers {
                        self.exports.insert(
                            module_export_name(&spec.exported).to_string(),
                            module_export_name(&spec.local).to_string(),
                        );
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    for spec in &export.specifiers {
                        let name = module_export_name(&spec.exported).to_string();
                        let local = module_export_name(&spec.local).to_string();
                        let key = format!("\0{name}");
                        self.names.insert(
                            key.clone(),
                            imported(&js_literal(&export.source), local, options),
                        );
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
        let (name, ty) = match declaration {
            Declaration::TSTypeAliasDeclaration(alias) if alias.type_parameters.is_none() => {
                (&alias.id.name, annotation(&alias.type_annotation))
            }
            Declaration::TSInterfaceDeclaration(interface)
                if interface.type_parameters.is_none() =>
            {
                let mut ty = object(&interface.body.body);
                if let Type::Object(fields, indexed, bases) = &mut ty {
                    if let Some(Type::Object(previous, index, parents)) =
                        self.names.remove(interface.id.name.as_str())
                    {
                        fields.extend(previous);
                        *indexed |= index;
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
            _ => return,
        };
        self.names.insert(name.to_string(), ty);
        if exported {
            self.exports.insert(name.to_string(), name.to_string());
        }
    }
}

fn annotation(ty: &TSType<'_>) -> Type {
    match ty {
        TSType::TSAnyKeyword(_) => Type::Gap("any"),
        TSType::TSUnknownKeyword(_) => Type::Gap("unknown"),
        TSType::TSParenthesizedType(inner) => annotation(&inner.type_annotation),
        TSType::TSTypeLiteral(literal) => object(&literal.members),
        TSType::TSUnionType(union) => Type::Union(union.types.iter().map(annotation).collect()),
        TSType::TSTypeReference(reference) => match &reference.type_name {
            TSTypeName::IdentifierReference(name) if reference.type_arguments.is_none() => {
                Type::Name(name.name.to_string())
            }
            _ => Type::Generic("generic or qualified type"),
        },
        _ => Type::Gap("not a configured executor"),
    }
}

fn object(members: &[TSSignature<'_>]) -> Type {
    let mut indexed = false;
    let mut fields = std::collections::BTreeMap::new();
    for member in members {
        indexed |= matches!(member, TSSignature::TSIndexSignature(_));
        if let TSSignature::TSPropertySignature(property) = member {
            if property.key.is_computed() {
                continue;
            }
            if let (Some(key), Some(ty)) =
                (property_key_name(&property.key), &property.type_annotation)
            {
                fields.insert(key.to_string(), annotation(&ty.type_annotation));
            }
        }
    }
    Type::Object(fields, indexed, Vec::new())
}
