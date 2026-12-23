//! Static string values of one program, for the `stringLiterals` query.
//!
//! The walk excludes only module specifiers, directives and positions that are
//! erased before runtime. Every other string, including one in a position this
//! list does not name, is reported: a caller can ignore an extra value but
//! cannot see a missing one.

use oxc_ast::ast::{
    BindingIdentifier, CallExpression, Class, Directive, ExportAllDeclaration,
    ExportFromDeclaration, Function, ImportDeclaration, ImportExpression, JSXAttribute,
    JSXAttributeValue, ModuleExportName, Program, PropertyDefinition, SimpleAssignmentTarget,
    StringLiteral, TSClassImplements, TSEnumDeclaration, TSExternalModuleDeclaration,
    TSExternalModuleReference, TSGlobalDeclaration, TSInterfaceDeclaration, TSNamespaceDeclaration,
    TSType, TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, TemplateLiteral, VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

mod import_options;
mod jsx_entities;
mod require;
mod values;
use values::{static_value, template_value};

/// One static string value and the line its literal starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringLiteralFact {
    pub line: u32,
    pub value: String,
}

pub(crate) fn collect(program: &Program<'_>) -> Vec<StringLiteralFact> {
    let source = program.source_text;
    if program.source_type.is_typescript_definition() {
        return Vec::new();
    }
    let mut collector = Collector::default();
    collector.visit_program(program);
    let mut found = collector.found;
    if collector.require.is_rebound() {
        found.append(&mut collector.require.specifiers);
    }
    found.sort_by_key(|(offset, _)| *offset);
    let mut line = 1;
    let mut counted = 0;
    found
        .into_iter()
        .map(|(offset, value)| {
            let offset = offset as usize;
            line += source[counted..offset]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count() as u32;
            counted = offset;
            StringLiteralFact { line, value }
        })
        .collect()
}

#[derive(Default)]
struct Collector {
    found: Vec<(u32, String)>,
    require: require::Require,
}

impl<'a> Visit<'a> for Collector {
    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.found
            .push((literal.span.start, literal.value.display().to_string()));
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        match template_value(template) {
            Some(found) => self.found.push(found),
            None => walk::walk_template_literal(self, template),
        }
    }

    fn visit_jsx_attribute(&mut self, attribute: &JSXAttribute<'a>) {
        match &attribute.value {
            // JSX attribute strings decode character references, not `\` escapes.
            Some(JSXAttributeValue::StringLiteral(literal)) => self.found.push((
                literal.span.start,
                jsx_entities::decode(&literal.value.display().to_string()),
            )),
            _ => walk::walk_jsx_attribute(self, attribute),
        }
    }

    // Directives and module specifiers.
    fn visit_directive(&mut self, _: &Directive<'a>) {}
    fn visit_export_from_declaration(&mut self, _: &ExportFromDeclaration<'a>) {}
    fn visit_export_all_declaration(&mut self, _: &ExportAllDeclaration<'a>) {}
    fn visit_module_export_name(&mut self, _: &ModuleExportName<'a>) {}
    fn visit_ts_external_module_reference(&mut self, _: &TSExternalModuleReference<'a>) {}

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        self.require.record_import(import);
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        if static_value(&import.source).is_none() {
            self.visit_expression(&import.source);
        }
        if let Some(options) = &import.options {
            self.visit_import_options(options);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        match require::specifier(call) {
            Some(specifier) => {
                self.require.specifiers.push(specifier);
                for argument in call.arguments.iter().skip(1) {
                    self.visit_argument(argument);
                }
            }
            None => walk::walk_call_expression(self, call),
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if self.require.record_declarator(declarator) {
            if let Some(init) = &declarator.init {
                self.visit_expression(init);
            }
        } else {
            walk::walk_variable_declarator(self, declarator);
        }
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.require.record_binding(&identifier.name);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) = target {
            self.require.record_binding(&identifier.name);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    // Type-only positions and ambient declarations.
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_type_annotation(&mut self, _: &TSTypeAnnotation<'a>) {}
    fn visit_ts_type_parameter_declaration(&mut self, _: &TSTypeParameterDeclaration<'a>) {}
    fn visit_ts_type_parameter_instantiation(&mut self, _: &TSTypeParameterInstantiation<'a>) {}
    fn visit_ts_interface_declaration(&mut self, _: &TSInterfaceDeclaration<'a>) {}
    fn visit_ts_type_alias_declaration(&mut self, _: &TSTypeAliasDeclaration<'a>) {}
    fn visit_ts_class_implements(&mut self, _: &TSClassImplements<'a>) {}
    fn visit_ts_external_module_declaration(&mut self, _: &TSExternalModuleDeclaration<'a>) {}
    fn visit_ts_global_declaration(&mut self, _: &TSGlobalDeclaration<'a>) {}

    fn visit_ts_namespace_declaration(&mut self, namespace: &TSNamespaceDeclaration<'a>) {
        if !namespace.declare {
            walk::walk_ts_namespace_declaration(self, namespace);
        }
    }

    fn visit_ts_enum_declaration(&mut self, declaration: &TSEnumDeclaration<'a>) {
        if !declaration.declare {
            walk::walk_ts_enum_declaration(self, declaration);
        }
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if !declaration.declare {
            walk::walk_variable_declaration(self, declaration);
        }
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        if !function.declare {
            walk::walk_function(self, function, flags);
        }
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if !class.declare {
            walk::walk_class(self, class);
        }
    }

    fn visit_property_definition(&mut self, property: &PropertyDefinition<'a>) {
        if property.declare {
            self.visit_decorators(&property.decorators);
        } else {
            walk::walk_property_definition(self, property);
        }
    }
}
