mod constants;
mod factory;
mod inputs;
pub use inputs::direct_jsx_reads;
mod render;
mod selection;
mod syntax;

use crate::fx::FxHashMap;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, Expression, FormalParameters, Function, FunctionBody,
    IdentifierReference, JSXAttributeItem, JSXAttributeName, JSXChild, JSXElement, JSXElementName,
    JSXMemberExpressionObject, JSXOpeningElement, ObjectExpression, ObjectMethodKind,
    ObjectPropertyKind, Program, Statement, VariableDeclaration,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::GetSpan;

#[derive(Clone, Debug, Default)]
pub struct FileFacts {
    pub jsx_reads: FxHashMap<SymbolId, usize>,
    pub roots: FxHashMap<String, SymbolId>,
    pub objects: FxHashMap<SymbolId, Shape>,
    pub inputs: FxHashMap<SymbolId, inputs::Input>,
    pub components: FxHashMap<SymbolId, Component>,
    pub default_component: Option<Component>,
    pub uses: Vec<Site>,
    pub forwarding_spreads: FxHashMap<u32, SymbolId>,
}

#[derive(Clone, Debug)]
pub enum Shape {
    Object(Vec<Attribute>),
    Alternatives(Box<[Shape; 2]>),
    Binding(SymbolId),
    ImportedCall(SymbolId),
    Unknown,
}

#[derive(Clone, Debug)]
pub enum Attribute {
    Key(String),
    Spread {
        offset: u32,
        shape: Shape,
        value: String,
    },
    Unknown,
}

#[derive(Clone, Debug)]
pub enum Tag {
    Intrinsic(String),
    Component(SymbolId, Option<String>),
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub tag: Tag,
    pub line: u32,
    pub attrs: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub binding: SymbolId,
    pub omitted: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Component {
    pub selected_keys: Option<Vec<String>>,
    pub parameter: Option<Parameter>,
    pub sites: Vec<Site>,
    pub complete: bool,
}

pub fn collect<'a>(source: &str, program: &'a Program<'a>, semantic: &Semantic<'a>) -> FileFacts {
    let scopes = semantic.scoping();
    let roots: FxHashMap<String, SymbolId> = scopes
        .get_bindings(scopes.root_scope_id())
        .iter()
        .map(|(name, symbol)| (name.to_string(), *symbol))
        .collect();
    let jsx_reads = roots
        .values()
        .filter_map(|&id| {
            let imported = scopes.symbol_flags(id).is_import();
            direct_jsx_reads(scopes, semantic.nodes(), id, !imported).map(|count| (id, count))
        })
        .collect();
    let mut collector = Collector {
        semantic,
        facts: FileFacts {
            roots,
            jsx_reads,
            ..FileFacts::default()
        },
        line_breaks: source
            .bytes()
            .enumerate()
            .filter_map(|(offset, byte)| (byte == b'\n').then_some(offset as u32))
            .collect(),
    };
    collector.visit_program(program);
    collector.facts
}

struct Collector<'s, 'a> {
    semantic: &'s Semantic<'a>,
    facts: FileFacts,
    line_breaks: Vec<u32>,
}

impl<'a> Visit<'a> for Collector<'_, 'a> {
    fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
        if matches!(
            opening.name,
            JSXElementName::IdentifierReference(_) | JSXElementName::MemberExpression(_)
        ) && !opening.attributes.is_empty()
        {
            self.facts.uses.push(self.site(opening));
        }
        walk::walk_jsx_opening_element(self, opening);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_semantic::ScopeFlags) {
        if let Some(binding) = function.id.as_ref().and_then(|id| id.symbol_id.get()) {
            if !self.semantic.scoping().symbol_is_mutated(binding) {
                let component = self.function_component(function);
                let exported = !function.is_function_declaration()
                    || matches!(
                        self.semantic.nodes().parent_kind(function.node_id()),
                        AstKind::ExportDeclaration(_) | AstKind::ExportDefaultDeclaration(_)
                    );
                self.record_component(binding, component, &function.params, exported);
            }
        }
        walk::walk_function(self, function, flags);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if declaration.kind.is_const() {
            for declarator in &declaration.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&declarator.id, &declarator.init)
                {
                    if let Some(binding) = id.symbol_id.get() {
                        let exported = matches!(
                            self.semantic.nodes().parent_kind(declaration.node_id()),
                            AstKind::ExportDeclaration(_)
                        );
                        self.record_const(binding, init.get_inner_expression(), exported);
                    }
                }
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        self.facts.default_component = match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function)
                if function.id.is_none() =>
            {
                Some(self.function_component(function))
            }
            declaration => declaration.as_expression().and_then(|expression| {
                match expression.get_inner_expression() {
                    Expression::ArrowFunctionExpression(arrow) => Some(self.arrow_component(arrow)),
                    _ => None,
                }
            }),
        };
        walk::walk_export_default_declaration(self, export);
    }
}
