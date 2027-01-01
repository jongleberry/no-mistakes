//! Every place of a module that sends a value as a header.
use super::super::csp_strings::{eval_static_string, is_header_identifier};
use super::super::scopes::LexicalScopes;
use super::names::{place_of_names, trailing_name, Names, Place};
use super::senders::{meta_policy, sets_header};
use crate::csp_allowed_origins::findings::Sender;
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrayExpression, AssignmentExpression, AssignmentTarget, CallExpression, Expression,
    ObjectExpression, ObjectProperty, ObjectPropertyKind,
};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};

struct Sent {
    place: Place,
    /// The name is a literal, which the visitor reads without help.
    literal: bool,
    /// The array that holds the name and the value.
    pair: Option<Span>,
}

/// The value that is sent, and how.
pub(super) struct Places(FxHashMap<Span, Sent>);

impl Places {
    pub(super) fn find(semantic: &Semantic<'_>, module: &LexicalScopes) -> Self {
        let names = Names { semantic, module };
        let mut places = Self(FxHashMap::default());
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::ObjectExpression(object) => places.add_object(object, &names),
                AstKind::ObjectProperty(property) => places.add_property(property, &names),
                AstKind::CallExpression(call) => places.add_call(call, &names),
                AstKind::ArrayExpression(array) => places.add_pair(array, &names),
                AstKind::AssignmentExpression(it) => places.add_assignment(it, &names),
                AstKind::JSXOpeningElement(element) => {
                    if let Some(value) = meta_policy(element) {
                        places.add(value, Some(Place::Enforced), true);
                    }
                }
                _ => {}
            }
        }
        places
    }

    pub(super) fn get(&self, span: Span) -> Option<&Place> {
        self.0.get(&span).map(|sent| &sent.place)
    }

    /// Whether a place sends something that the browser may not enforce.
    pub(super) fn any_unproven(&self) -> bool {
        self.0
            .values()
            .any(|sent| matches!(sent.place, Place::Held(_)))
    }

    pub(super) fn enforces_within(&self, span: Span) -> bool {
        self.0.iter().any(|(value, sent)| {
            matches!(sent.place, Place::Enforced) && span.contains_inclusive(*value)
        })
    }

    /// The values that the visitor has to hold at the place itself.
    pub(super) fn held(self) -> impl Iterator<Item = (Span, Sender)> {
        self.0
            .into_iter()
            .filter_map(|(span, sent)| match (sent.place, sent.pair) {
                (Place::Held(Sender::Named { name, .. }), Some(array)) => {
                    Some((array, Sender::Pair { name, list: true }))
                }
                (Place::Held(sender), _) if !sent.literal => Some((span, sender)),
                _ => None,
            })
    }

    fn add(&mut self, value: Span, place: Option<Place>, literal: bool) {
        if let Some(place) = place {
            let pair = None;
            self.0.insert(
                value,
                Sent {
                    place,
                    literal,
                    pair,
                },
            );
        }
    }

    fn add_named<'a>(
        &mut self,
        name: &Expression<'a>,
        value: Span,
        is_header: bool,
        names: &Names<'_, 'a>,
    ) {
        let literal = eval_static_string(name).is_some();
        self.add(value, names.place(name, is_header), literal);
    }

    /// `{ key: NAME, value }`, with the name in `key`, `name` or `header`.
    fn add_object<'a>(&mut self, object: &ObjectExpression<'a>, names: &Names<'_, 'a>) {
        let value_of = |wanted: &[&str]| {
            object
                .properties
                .iter()
                .find_map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) if !property.key.is_computed() => {
                        let key = static_property_key_name(&property.key)?;
                        wanted
                            .iter()
                            .any(|name| key.eq_ignore_ascii_case(name))
                            .then_some(&property.value)
                    }
                    _ => None,
                })
        };
        if let (Some(name), Some(value)) =
            (value_of(&["key", "name", "header"]), value_of(&["value"]))
        {
            self.add_named(name, value.span(), true, names);
        }
    }

    /// `{ "<header>": value }` or `{ [NAME]: value }`.
    fn add_property<'a>(&mut self, property: &ObjectProperty<'a>, names: &Names<'_, 'a>) {
        let value = property.value.span();
        if let Some(key) = static_property_key_name(&property.key) {
            self.add(
                value,
                place_of_names(&[key.into_owned()]),
                !property.key.is_computed(),
            );
        } else if let Some(key) = property.key.as_expression() {
            self.add(value, names.place(key, true), false);
        }
    }

    /// `headers.set(NAME, value)`.
    fn add_call<'a>(&mut self, call: &CallExpression<'a>, names: &Names<'_, 'a>) {
        let (Some(name), Some(value)) = (
            call.arguments.first().and_then(|arg| arg.as_expression()),
            call.arguments.get(1).and_then(|arg| arg.as_expression()),
        ) else {
            return;
        };
        self.add_named(name, value.span(), sets_header(call), names);
    }

    /// `[NAME, value]`, one pair of a header list.
    fn add_pair<'a>(&mut self, array: &ArrayExpression<'a>, names: &Names<'_, 'a>) {
        let [name, value] = array.elements.as_slice() else {
            return;
        };
        if let (Some(name), Some(value)) = (name.as_expression(), value.as_expression()) {
            // An array of two header objects or pairs is a list, not itself a pair.
            let identifier = matches!(unwrap_ts_wrappers(name), Expression::Identifier(_));
            self.add_named(name, value.span(), identifier, names);
            if let Some(sent) = self.0.get_mut(&value.span()) {
                sent.pair = Some(array.span);
            }
        }
    }

    /// `headers[NAME] = value` or `headers[NAME].value = value`.
    fn add_assignment<'a>(&mut self, it: &AssignmentExpression<'a>, names: &Names<'_, 'a>) {
        let member = match &it.left {
            AssignmentTarget::ComputedMemberExpression(member) => member,
            AssignmentTarget::StaticMemberExpression(outer) => {
                match unwrap_ts_wrappers(&outer.object) {
                    Expression::ComputedMemberExpression(member) => member,
                    _ => return,
                }
            }
            _ => return,
        };
        let is_header = trailing_name(&member.object).is_some_and(is_header_identifier);
        self.add_named(&member.expression, it.right.span(), is_header, names);
    }
}
