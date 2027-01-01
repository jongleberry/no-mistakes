use super::{BindingState, ScopeVisitor};
use crate::embedded::source_positions::Expansions;
use crate::embedded::{tags, unpublished_sql_text, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference, ObjectPropertyKind};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
mod aliases;
mod apply;
mod holders;
mod splice;
mod stable_members;
pub(in crate::embedded::walk) use holders::Holder;
type Members = HashMap<String, String>;
pub(super) struct Splice {
    name: String,
    literal: String,
    placeholder: u32,
}
#[derive(Default)]
pub(super) struct LiteralObjects {
    frames: Vec<HashMap<String, Members>>,
    pub(super) closed: super::closed_values::ClosedValues,
    stable_members: stable_members::StableMembers,
    /// Numeric literals belong to the declaration, never to its spelling or to a SQL builder.
    pub(super) numbers: HashMap<std::num::NonZeroU32, f64>,
    text_consts: Vec<HashSet<String>>,
    pub(in crate::embedded::walk) held: Vec<HashSet<String>>,
    pub(in crate::embedded::walk) fragment_consts: Vec<HashSet<String>>,
    pub(in crate::embedded::walk) holders: Vec<HashMap<String, Holder>>,
    /// `(copy, source)` pairs for `const copy = source`: one object behind
    /// both names, so a mutation through either reaches every alias. Each
    /// edge keeps the slot it was pushed into — a dead one is taken, never
    /// moved — so the adjacency ids stay valid without a rebuild.
    alias_edges: Vec<Option<(String, String)>>,
    /// The edges indexed both ways by name as id sets: component queries
    /// expand one binding's neighbors instead of scanning the edges, and a
    /// scope pop removes only what it owns instead of rebuilding the rest.
    alias_adjacency: HashMap<String, HashSet<usize>>,
    /// The edge ids grouped by owning depth — the deeper binding's scope
    /// index: an edge dies when that scope pops, so a copy inside one
    /// function never chains a same-named binding in a sibling into its
    /// mutation component, and the pop drains exactly its own group.
    alias_depths: Vec<Vec<usize>>,
    /// `let` bindings a holder is recorded for, per scope: rebindable, so a
    /// read inside a nested function cannot know which replacement the
    /// invocation sees. Scoped exactly as the holders are — a flat name set
    /// would treat a constant in one function as rebindable for a `let` of
    /// the same name in a sibling.
    pub(in crate::embedded::walk) mutable_holders: Vec<HashSet<String>>,
    poisoned: HashSet<String>,
    literals: RefCell<Vec<Splice>>,
    /// What `spliced_template` or `compose::tagged::splice` put in each hole, to map the lines of its text.
    pub(in crate::embedded::walk) expansions: RefCell<Expansions>,
    pub(super) read_spans: Vec<u32>,
    pub(super) member_uses: Vec<oxc_span::Span>,
}

#[rustfmt::skip]
impl LiteralObjects {
    pub(super) fn push_frame(&mut self) {
        self.frames.push(HashMap::new());
        self.closed.push();
        self.stable_members.push_frame();
        self.text_consts.push(HashSet::new()); self.held.push(HashSet::new());
        self.fragment_consts.push(HashSet::new());
        self.holders.push(HashMap::new());
        self.mutable_holders.push(HashSet::new());
    }
    pub(super) fn pop_frame(&mut self) {
        self.frames.pop();
        self.closed.pop();
        self.stable_members.pop_frame();
        self.text_consts.pop(); self.held.pop();
        self.fragment_consts.pop();
        self.holders.pop();
        self.mutable_holders.pop();
        self.retain_live_aliases();
    }
    fn object<'a>(&'a self, scopes: &'a [HashMap<String, BindingState>], name: &str) -> Option<&'a Members> {
        for (frame, scope) in self.frames.iter().zip(scopes).rev() {
            if scope.contains_key(name) { return frame.get(name); }
        }
        None
    }
    pub(super) fn is_text_const(&self, scopes: &[HashMap<String, BindingState>], name: &str) -> bool {
        for (names, scope) in self.text_consts.iter().zip(scopes).rev() {
            if scope.contains_key(name) { return names.contains(name); }
        }
        false
    }
    fn poison_id(&mut self, scopes: &[HashMap<String, BindingState>], name: &str) {
        self.poison_holder(scopes, name);
        self.stable_members.poison(scopes, name);
        self.poisoned.extend(self.closed.roots(scopes,name));
        if self.object(scopes, name).is_some() || self.closed.has(scopes, name) { self.poisoned.insert(name.to_string()); }
    }
}

#[rustfmt::skip]
fn object_members(expr: &Expression<'_>) -> Option<Members> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else { return None };
    let mut members = Members::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
        if property.key.is_computed() || property.shorthand { return None; }
        let value = match unwrap_ts_wrappers(&property.value) {
            Expression::StringLiteral(literal) => no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => unpublished_sql_text(&property.value)?,
            _ => return None,
        };
        members.insert(static_property_key_name(&property.key)?.to_string(), value);
    }
    Some(members)
}

#[rustfmt::skip]
impl ScopeVisitor<'_> {
    pub(super) fn note_const_object(&mut self, type_annotation: Option<&oxc_ast::ast::TSTypeAnnotation<'_>>, init: &Expression<'_>, scope_index: usize, name: &str) {
        self.note_closed_const(type_annotation, init, scope_index, name);
        self.note_stable_members(init, scope_index, name); self.note_held_object(init, scope_index, name);
        let Some(members) = object_members(init) else { return };
        if let Some(frame) = self.literal_objects.frames.get_mut(scope_index) {
            frame.insert(name.to_string(), members);
        }
    }
    pub(super) fn note_text_const(&mut self, init: &Expression<'_>, scope_index: usize, name: &str, closed_text: bool) {
        let text = closed_text || matches!(unwrap_ts_wrappers(init), Expression::StringLiteral(_) | Expression::TemplateLiteral(_));
        if text {
            if let Some(names) = self.literal_objects.text_consts.get_mut(scope_index) {
                names.insert(name.to_string());
            }
        }
    }
    /// `export const` objects can be written by importers. Scalar consts stay.
    pub(super) fn poison_exported_const_objects(&mut self, decl: &oxc_ast::ast::ExportDeclaration<'_>) {
        let oxc_ast::ast::Declaration::VariableDeclaration(var) = &decl.declaration else { return };
        for declarator in &var.declarations {
            let oxc_ast::ast::BindingPattern::BindingIdentifier(ident) = &declarator.id else { continue };
            if let Some(init)=&declarator.init { self.forget_closed_flat_export(ident.name.as_str(),init); }
            self.literal_objects.poison_id(&self.scopes, ident.name.as_str());
        }
    }
    pub(super) fn poison_closed_roots(&mut self, roots:Vec<String>) { self.literal_objects.poisoned.extend(roots); }
    pub(in crate::embedded::walk) fn mutates_object(&self, name: &str, position: u32) -> bool { self.literal_objects.closed.domains.reassigned.mutates_object(name, position) }
    pub(in crate::embedded::walk) fn call_may_write(&self, name: &str, position: u32) -> bool {
        self.literal_objects.closed.domains.reassigned.call_may_write(name, position)
    }
    pub(in crate::embedded::walk) fn mutates_shared(&self, name: &str, position: u32) -> bool { self.literal_objects.closed.domains.reassigned.mutates_shared(name, position) }
    pub(in crate::embedded::walk) fn declares_locally(&self, name: &str, position: u32) -> bool { self.literal_objects.closed.domains.reassigned.declares_locally(name, position) }
    pub(super) fn classified_const_template(&self, expr: &Expression<'_>, is_const: bool) -> (Option<String>, EmbeddedSqlKind) {
        if is_const {
            if let Some(text) = super::resolve::compose::static_fragment(expr, self) {
                return tags::kind_for_const(text, true);
            }
        }
        (unpublished_sql_text(expr), EmbeddedSqlKind::Dynamic)
    }
    pub(super) fn exempt_literal_read(&mut self, object: &Expression<'_>) {
        let Expression::Identifier(ident) = unwrap_ts_wrappers(object) else { return };
        let name = ident.name.as_str();
        if self.literal_objects.object(&self.scopes, name).is_some() || self.literal_objects.stable_members.has(&self.scopes, name) || self.literal_objects.closed.has(&self.scopes, name) || self.literal_objects.holder(&self.scopes, name).is_some() || super::closed_values::imported_record::is_import_binding(self, name) {
            self.literal_objects.read_spans.push(ident.span.start);
        }
    }
    pub(super) fn poison_literal_reference(&mut self, ident: &IdentifierReference<'_>) {
        if !self.literal_objects.read_spans.contains(&ident.span.start) {
            let name = ident.name.as_str();
            super::closed_values::imported_record::poison_reference(self, name);
            self.literal_objects.poison_id(&self.scopes, name);
        }
    }
    pub(super) fn poison_literal_callee(&mut self, call: &CallExpression<'_>) {
        let object = match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => &member.object,
            Expression::ComputedMemberExpression(member) => &member.object,
            _ => return,
        };
        if let Expression::Identifier(ident) = unwrap_ts_wrappers(object) {
            self.literal_objects.poison_id(&self.scopes, ident.name.as_str());
        }
    }
    pub(super) fn finish_const_splices(&mut self) {
        for call in &mut self.calls { apply::apply_call(&self.literal_objects, call); }
        for query in self.inventory_helpers.queries.values_mut() { apply::apply_call(&self.literal_objects, query); }
        for arm in self.object_queries.values_mut().flat_map(|query| &mut query.arms) { apply::apply_arm(&self.literal_objects, arm); }
        for starts in self.query_starts.calls.values_mut() { apply::apply_starts(&self.literal_objects, starts); }
        for pending in &mut self.pending_calls { apply::apply_call(&self.literal_objects, &mut pending.call); }
        for fragment in &mut self.fragments {
            let _ = apply::apply_optional(&self.literal_objects, &mut fragment.sql_text, &mut Vec::new(), &mut fragment.recovered_placeholder_positions, 1);
        }
        for group in &mut self.fragment_variants {
            for variant in group { apply::apply_variant(&self.literal_objects, variant); }
        }
    }
}
