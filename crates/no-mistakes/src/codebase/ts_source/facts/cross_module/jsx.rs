mod render;
mod syntax;

use crate::fx::FxHashMap;
use oxc_ast::ast::*;
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::GetSpan;

#[derive(Clone, Debug, Default)]
pub(crate) struct FileFacts {
    pub(crate) roots: FxHashMap<String, SymbolId>,
    pub(crate) objects: FxHashMap<SymbolId, Shape>,
    pub(crate) components: FxHashMap<SymbolId, Component>,
    pub(crate) default_component: Option<Component>,
    pub(crate) uses: Vec<Site>,
    pub(crate) forwarding_spreads: FxHashMap<u32, SymbolId>,
}

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Object(Vec<Attribute>),
    Binding(SymbolId),
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) enum Attribute {
    Key(String),
    Spread { offset: u32, shape: Shape },
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) enum Tag {
    Intrinsic(String),
    Component(SymbolId, Option<String>),
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct Site {
    pub(crate) tag: Tag,
    pub(crate) line: u32,
    pub(crate) attrs: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub(crate) struct Parameter {
    pub(crate) binding: SymbolId,
    pub(crate) omitted: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Component {
    pub(crate) parameter: Option<Parameter>,
    pub(crate) sites: Vec<Site>,
    pub(crate) complete: bool,
}

pub(super) fn collect<'a>(
    source: &str,
    program: &'a Program<'a>,
    semantic: &Semantic<'a>,
) -> FileFacts {
    let scopes = semantic.scoping();
    let roots = scopes
        .get_bindings(scopes.root_scope_id())
        .iter()
        .map(|(name, symbol)| (name.to_string(), *symbol))
        .collect();
    let mut collector = Collector {
        semantic,
        facts: FileFacts {
            roots,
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
        ) && opening
            .attributes
            .iter()
            .any(|attr| matches!(attr, JSXAttributeItem::SpreadAttribute(_)))
        {
            self.facts.uses.push(self.site(opening));
        }
        walk::walk_jsx_opening_element(self, opening);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_semantic::ScopeFlags) {
        if let Some(binding) = function.id.as_ref().and_then(|id| id.symbol_id.get()) {
            if !self.semantic.scoping().symbol_is_mutated(binding) {
                let component = self.function_component(function);
                self.facts.components.insert(binding, component);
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

impl<'a> Collector<'_, 'a> {
    fn record_const(&mut self, binding: SymbolId, init: &Expression<'a>, exported: bool) {
        let component = match init {
            Expression::ArrowFunctionExpression(arrow) => Some(self.arrow_component(arrow)),
            Expression::FunctionExpression(function) => Some(self.function_component(function)),
            _ => None,
        };
        if let Some(component) = component {
            self.facts.components.insert(binding, component);
        } else if !exported
            && matches!(init, Expression::ObjectExpression(_))
            && self.spread_only_binding(binding)
        {
            self.facts.objects.insert(binding, self.shape(init));
        }
    }

    fn spread_only_binding(&self, binding: SymbolId) -> bool {
        let scopes = self.semantic.scoping();
        scopes.get_resolved_references(binding).all(|reference| {
            let nodes = self.semantic.nodes();
            let mut node = reference.node_id();
            loop {
                match nodes.parent_kind(node) {
                    AstKind::JSXSpreadAttribute(_) => return true,
                    AstKind::SpreadElement(_) => {
                        return matches!(
                            nodes.parent_kind(nodes.parent_id(node)),
                            AstKind::ObjectExpression(_)
                        );
                    }
                    AstKind::ParenthesizedExpression(_)
                    | AstKind::TSAsExpression(_)
                    | AstKind::TSSatisfiesExpression(_)
                    | AstKind::TSNonNullExpression(_) => {
                        node = nodes.parent_id(node);
                    }
                    _ => return false,
                }
            }
        })
    }
}
