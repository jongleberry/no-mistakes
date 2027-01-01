//! Follows a constant to every place that reads it.
use super::places::Places;
use super::taker::Taker;
use super::uses::Uses;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;

pub(super) struct Flow<'s, 'a> {
    semantic: &'s Semantic<'a>,
    places: &'s Places,
    /// The symbols being followed, so that a cycle ends.
    active: Vec<SymbolId>,
    /// Whether a cycle was cut, which leaves the uses of an inner symbol partial.
    cut: bool,
    known: FxHashMap<(SymbolId, Option<String>), Uses>,
}

impl<'s, 'a> Flow<'s, 'a> {
    pub(super) fn new(semantic: &'s Semantic<'a>, places: &'s Places) -> Self {
        Self {
            semantic,
            places,
            active: Vec::new(),
            cut: false,
            known: FxHashMap::default(),
        }
    }

    pub(super) fn declaration(&self, symbol: SymbolId) -> AstKind<'a> {
        self.semantic.symbol_declaration(symbol).kind()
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
        let mut passed_to_call = false;
        loop {
            if let Some(place) = self.places.get(nodes.kind(node).span()) {
                return Uses::of(place);
            }
            let parent = nodes.parent_id(node);
            (node, property) = match Taker::of(self.semantic, node) {
                Taker::Variable(symbol) => return self.symbol_uses(symbol, property.as_deref()),
                Taker::Symbol(symbol) => return self.symbol_uses(symbol, None),
                // Testing a call result says nothing about where its argument went.
                Taker::Test if passed_to_call => return Uses::other(),
                Taker::Test => return Uses::default(),
                Taker::Unknown => return Uses::other(),
                Taker::Function(function) => (function, None),
                Taker::Property(name) => (parent, name),
                Taker::Wrapper => (parent, property),
                Taker::Expression => {
                    let arguments = match nodes.kind(parent) {
                        AstKind::CallExpression(call) => call.arguments.as_slice(),
                        AstKind::NewExpression(new) => new.arguments.as_slice(),
                        _ => &[],
                    };
                    passed_to_call |= arguments.iter().any(|argument| {
                        argument.span().contains_inclusive(nodes.kind(node).span())
                    });
                    (parent, None)
                }
            };
        }
    }
}
