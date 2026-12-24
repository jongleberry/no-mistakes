//! Follows a constant to every place that reads it.
use super::places::Places;
use super::uses::Uses;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, LogicalOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashMap;

pub(super) struct Flow<'s, 'a> {
    semantic: &'s Semantic<'a>,
    places: &'s Places,
    /// The symbols being followed, so that a cycle ends.
    active: Vec<SymbolId>,
    /// Whether a cycle was cut, which leaves the uses of an inner symbol partial.
    cut: bool,
    known: HashMap<(SymbolId, Option<String>), Uses>,
}

impl<'s, 'a> Flow<'s, 'a> {
    pub(super) fn new(semantic: &'s Semantic<'a>, places: &'s Places) -> Self {
        Self {
            semantic,
            places,
            active: Vec::new(),
            cut: false,
            known: HashMap::new(),
        }
    }

    pub(super) fn declaration(&self, symbol: SymbolId) -> AstKind<'a> {
        self.semantic.symbol_declaration(symbol).kind()
    }

    /// The variable that an assignment such as `policy = value` writes.
    pub(super) fn assigned_symbol(&self, target: &AssignmentTarget<'_>) -> Option<SymbolId> {
        let AssignmentTarget::AssignmentTargetIdentifier(identifier) = target else {
            return None;
        };
        let scoping = self.semantic.scoping();
        scoping
            .get_reference(identifier.reference_id.get()?)
            .symbol_id()
    }

    /// The uses of `symbol`, or of one `property` of the object it holds.
    pub(super) fn symbol_uses(&mut self, symbol: SymbolId, property: Option<&str>) -> Uses {
        if self.active.contains(&symbol) {
            self.cut = true;
            return Uses::default();
        }
        let key = (symbol, property.map(str::to_owned));
        if let Some(uses) = self.known.get(&key) {
            return uses.clone();
        }
        self.active.push(symbol);
        let mut uses = Uses::default();
        let mut is_read = self.is_exported(symbol);
        uses.other = is_read;
        let references: Vec<NodeId> = self
            .semantic
            .symbol_references(symbol)
            .filter(|reference| reference.is_read() && !reference.is_type())
            .map(oxc_semantic::Reference::node_id)
            .collect();
        for mut node in references {
            if let Some(property) = property {
                let parent = self.semantic.nodes().parent_id(node);
                if let AstKind::StaticMemberExpression(member) = self.semantic.nodes().kind(parent)
                {
                    if member.property.name.as_str() != property {
                        continue;
                    }
                    node = parent;
                }
            }
            is_read = true;
            uses.merge(self.value_uses(node));
        }
        self.active.pop();
        if !is_read {
            uses = Uses::other();
        }
        self.cut &= !self.active.is_empty();
        if !self.cut {
            self.known.insert(key, uses.clone());
        }
        uses
    }

    fn is_exported(&self, symbol: SymbolId) -> bool {
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        self.semantic
            .nodes()
            .ancestor_kinds(declaration)
            .take(2)
            .any(|kind| kind.is_module_declaration())
    }

    /// Climbs from a value to the header, variable or function that takes it.
    fn value_uses(&mut self, mut node: NodeId) -> Uses {
        let nodes = self.semantic.nodes();
        // The property of an object literal that holds the value.
        let mut property = None;
        loop {
            let span = nodes.kind(node).span();
            if let Some(place) = self.places.get(span) {
                return Uses::of(place);
            }
            let parent = nodes.parent_id(node);
            match nodes.kind(parent) {
                AstKind::VariableDeclarator(declarator) => {
                    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                        return Uses::other();
                    };
                    return self.symbol_uses(id.symbol_id(), property.as_deref());
                }
                AstKind::AssignmentExpression(assignment) => {
                    return match self.assigned_symbol(&assignment.left) {
                        Some(symbol) => self.symbol_uses(symbol, None),
                        None => Uses::other(),
                    };
                }
                AstKind::ReturnStatement(_) => {
                    let Some(function) = nodes
                        .ancestor_ids(parent)
                        .find(|id| nodes.kind(*id).is_function_like())
                    else {
                        return Uses::other();
                    };
                    if let AstKind::Function(declared) = nodes.kind(function) {
                        if let Some(id) = declared.id.as_ref().filter(|_| declared.is_declaration())
                        {
                            return self.symbol_uses(id.symbol_id(), None);
                        }
                    }
                    property = None;
                    node = function;
                    continue;
                }
                // A test reads the value without sending it.
                AstKind::IfStatement(_) | AstKind::UnaryExpression(_) => return Uses::default(),
                AstKind::LogicalExpression(it)
                    if it.operator == LogicalOperator::And && it.left.span() == span =>
                {
                    return Uses::default();
                }
                AstKind::ConditionalExpression(it) if it.test.span() == span => {
                    return Uses::default();
                }
                AstKind::ObjectProperty(it) => {
                    if it.key.span().contains_inclusive(span) && !it.shorthand {
                        return Uses::other();
                    }
                    property = static_property_key_name(&it.key).map(|key| key.into_owned());
                }
                AstKind::ObjectExpression(_)
                | AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_) => {}
                kind if kind.is_statement()
                    || kind.is_module_declaration()
                    || matches!(
                        kind,
                        AstKind::Program(_)
                            | AstKind::FunctionBody(_)
                            | AstKind::FormalParameter(_)
                            | AstKind::Class(_)
                    ) =>
                {
                    return Uses::other();
                }
                _ => property = None,
            }
            node = parent;
        }
    }
}
