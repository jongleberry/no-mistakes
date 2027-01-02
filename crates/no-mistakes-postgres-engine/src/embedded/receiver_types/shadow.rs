use super::{Module, Type};
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind};

impl Module {
    pub(super) fn shadow_default_export(&mut self, export: &ExportDefaultDeclarationKind<'_>) {
        match export {
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(it) => {
                self.shadowed_types.insert(it.id.name.to_string());
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    self.shadowed_types.insert(id.name.to_string());
                }
            }
            _ => {}
        }
    }

    pub(super) fn shadow_declaration(&mut self, declaration: &Declaration<'_>) {
        if !matches!(declaration, Declaration::FunctionDeclaration(_)) {
            if let Some(id) = declaration.id() {
                self.shadowed_types.insert(id.name.to_string());
            }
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
        Type::Name(name) | Type::Applied(name) | Type::Qualified(name, _) if hidden(name) => {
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
        Type::Method(items) => items
            .iter_mut()
            .for_each(|sig| shadow(&mut sig.result, start, shadows)),
        Type::Object(fields, ..) => fields
            .values_mut()
            .for_each(|ty| shadow(ty, start, shadows)),
        _ => {}
    }
}
