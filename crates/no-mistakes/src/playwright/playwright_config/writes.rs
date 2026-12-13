use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Program};
use oxc_ast::ast::{BindingPattern, IdentifierReference, VariableDeclarator};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use std::collections::{BTreeMap, BTreeSet};

mod calls;

/// Filter spread sources and check whether the previously resolved export was lost.
pub(super) fn filter_invalidates_export<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> bool {
    let count = bindings.len();
    exclude_written(program, bindings);
    bindings.len() != count && super::ast_nav::default_export_object(program, bindings).is_none()
}

// Initializers are not reliable spread sources once the binding or its
// properties have been written. Invalidate aliases of the same object too.
pub(crate) fn exclude_written(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
) {
    filter_writes(program, bindings, false);
}

pub(super) fn filter_writes(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
    name_only: bool,
) {
    if bindings.is_empty() {
        return;
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    let mut writes = Writes {
        semantic: &semantic,
        rebound: BTreeSet::new(),
        name_only,
        symbols: BTreeSet::new(),
        aliases: BTreeMap::new(),
    };
    writes.visit_program(program);
    // Keep identity through alias chains. Only project back to names at the
    // boundary with the parser's top-level initializer map.
    let mut pending: Vec<_> = writes.symbols.iter().copied().collect();
    while let Some(symbol) = pending.pop() {
        for target in writes.aliases.remove(&symbol).unwrap_or_default() {
            if writes.symbols.insert(target) {
                pending.push(target);
            }
        }
    }
    writes.symbols.extend(writes.rebound);
    for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
        if writes.symbols.contains(&symbol) {
            bindings.remove(scope.symbol_name(symbol));
        }
    }
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    rebound: BTreeSet<SymbolId>,
    symbols: BTreeSet<SymbolId>,
    aliases: BTreeMap<SymbolId, Vec<SymbolId>>,
    name_only: bool,
}

fn affects_selection(object: &Expression<'_>, key: &str) -> bool {
    // Replacing an array element or truncating a list changes its membership.
    if key == "length" || key.parse::<usize>().is_ok() {
        return object
            .get_inner_expression()
            .as_member_expression()
            .is_none_or(|member| {
                member
                    .static_property_name()
                    .and_then(|name| name.as_str())
                    .is_none_or(|name| matches!(name, "projects" | "testMatch" | "testIgnore"))
            });
    }
    matches!(
        key,
        "projects"
            | "name"
            | "testDir"
            | "testMatch"
            | "testIgnore"
            | "baseURL"
            | "testIdAttribute"
            | "use"
    )
}

impl Writes<'_, '_> {
    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }

    fn write(&mut self, id: &IdentifierReference<'_>) {
        if let Some(symbol) = self.symbol(id) {
            self.symbols.insert(symbol);
        }
    }

    fn relevant(&self, object: &Expression<'_>, key: &str) -> bool {
        if self.name_only {
            return key == "name"
                && object
                    .get_inner_expression()
                    .as_member_expression()
                    .is_none();
        }
        affects_selection(object, key)
    }

    fn record(&mut self, expression: &Expression<'_>) {
        let mut value = expression.get_inner_expression();
        while let Some(member) = value.as_member_expression() {
            value = member.object().get_inner_expression();
        }
        if let Expression::Identifier(id) = value {
            self.write(id);
        }
    }
}

impl<'a> Visit<'a> for Writes<'_, '_> {
    fn visit_variable_declarator(&mut self, declaration: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(binding), Some(Expression::Identifier(alias))) = (
            &declaration.id,
            declaration
                .init
                .as_ref()
                .map(Expression::get_inner_expression),
        ) {
            if let (Some(symbol), Some(target)) = (binding.symbol_id.get(), self.symbol(alias)) {
                self.aliases.entry(symbol).or_default().push(target);
            }
        }
        walk::walk_variable_declarator(self, declaration);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        match &assignment.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                // Rebinding a parameter leaves the object held by its caller intact.
                if let Some(symbol) = self.symbol(id) {
                    self.rebound.insert(symbol);
                }
            }
            // Writes to unrelated settings leave selection intact.
            AssignmentTarget::StaticMemberExpression(member)
                if self.relevant(&member.object, member.property.name.as_str()) =>
            {
                self.record(&member.object)
            }
            AssignmentTarget::ComputedMemberExpression(member)
                if member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .is_none_or(|key| self.relevant(&member.object, key)) =>
            {
                self.record(&member.object)
            }
            _ => {}
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.link_arguments(call);
        if let Some(member) = call.callee.as_member_expression() {
            match member.static_property_name().and_then(|key| key.as_str()) {
                Some(
                    "push" | "pop" | "shift" | "unshift" | "splice" | "reverse" | "sort" | "fill",
                ) if self.relevant(member.object(), "length") => self.record(member.object()),
                Some("assign" | "defineProperty" | "defineProperties") => {
                    if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression())
                    {
                        self.record(target);
                    }
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, call);
    }
}
