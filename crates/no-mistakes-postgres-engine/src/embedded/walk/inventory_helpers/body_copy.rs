//! Copies of an options object that a helper receives.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_spread::{static_name, Later};
use super::library_built::Built;
use super::model::{ExecutorOrigin, InventoryEffect};
use super::opened::property;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingIdentifier, Declaration, Expression, ObjectExpression, ObjectPropertyKind, Program,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::walk;
use oxc_span::GetSpan;

/// The property names of each `const` object literal of a module.
pub type ModuleObjects = FxHashMap<String, FxHashSet<String>>;

pub(super) fn module_objects(program: &Program<'_>) -> ModuleObjects {
    let mut objects = ModuleObjects::default();
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(declaration) => collect(declaration, &mut objects),
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(declaration) = &export.declaration {
                    collect(declaration, &mut objects);
                }
            }
            _ => {}
        }
    }
    objects
}

fn collect(declaration: &VariableDeclaration<'_>, objects: &mut ModuleObjects) {
    if declaration.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &declaration.declarations {
        let (Some(id), Some(init)) = (
            declarator.id.get_binding_identifier(),
            declarator.init.as_ref(),
        ) else {
            continue;
        };
        if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) {
            if let Some(names) = names(object, objects) {
                objects.insert(id.name.to_string(), names);
            }
        }
    }
}

fn names(object: &ObjectExpression<'_>, objects: &ModuleObjects) -> Option<FxHashSet<String>> {
    let mut names = FxHashSet::default();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(p) => names.extend([static_name(&p.key)?]),
            ObjectPropertyKind::MethodProperty(p) => names.extend([static_name(&p.key)?]),
            ObjectPropertyKind::SpreadProperty(spread) => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) else {
                    return None;
                };
                names.extend(objects.get(id.name.as_str())?.iter().cloned());
            }
        }
    }
    Some(names)
}

impl<'a> BodyWalker<'a, '_> {
    /// The property names of the module's `const` object that `value` names.
    pub(super) fn module_object(&self, value: &Expression<'a>) -> Option<&'a FxHashSet<String>> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(value) else {
            return None;
        };
        let name = id.name.as_str();
        let visible = self.lookup_binding(name).is_none() || self.module_level(name);
        self.ctx.module_objects.get(name).filter(|_| visible)
    }

    /// Bind the `const` object literal `init`: its known properties, or the
    /// options parameter that it copies.
    pub(super) fn bind_object(
        &mut self,
        id: &BindingIdentifier<'a>,
        object: &ObjectExpression<'a>,
        init: &Expression<'a>,
    ) -> bool {
        if object.properties.iter().any(|p| {
            matches!(p, ObjectPropertyKind::ObjectProperty(p) if self.is_arguments_read(&p.value))
        }) {
            return false;
        }
        let declared = id.span.start;
        let settled = self.ctx.object_changes.settled(declared);
        let binding =
            if let Some((fields, spreads, unknown_spread)) = self.object_fields(object, settled) {
                let built = Built::new(declared, object, fields, spreads, unknown_spread);
                if built.all_executors().next().is_none() {
                    self.visit_other_fields(init);
                }
                ScopeBinding::Options(built)
            } else if let Some(copy) = self.copy_parameter(object, settled) {
                ScopeBinding::Tracked(copy)
            } else {
                return false;
            };
        self.bind_in_scope(id.name.to_string(), binding);
        true
    }

    /// `const quiet = { ...options, notify: false }` in a helper: what `quiet`
    /// holds of the parameter. The other properties are walked like any other use,
    /// and replace nothing in a copy that is changed later.
    pub(super) fn copy_parameter(
        &mut self,
        object: &ObjectExpression<'a>,
        settled: bool,
    ) -> Option<TrackedBinding> {
        if !self.ctx.opened.is_empty() {
            return None;
        }
        let mut copied = None;
        for (index, item) in object.properties.iter().enumerate() {
            let ObjectPropertyKind::SpreadProperty(spread) = item else {
                continue;
            };
            let Some(source) = resolve_tracked_expr(self, &spread.argument) else {
                continue;
            };
            let rest = &object.properties[index + 1..];
            let whole = !source.callable_only
                && !matches!(source.origin, ExecutorOrigin::ParamUnmodeled(..))
                && (property(&source.origin).is_none()
                    || self.later(rest, "query") == Later::Keeps);
            if copied.is_some() || !whole {
                return None;
            }
            let source = source.passed_by(&spread.argument);
            let origin = self.without_replaced(source.origin, rest, settled);
            copied = Some((index, origin, source.gap));
        }
        let (at, origin, gap) = copied?;
        for (index, item) in object.properties.iter().enumerate() {
            if index != at {
                walk::walk_object_property_kind(self, item);
            }
        }
        Some(TrackedBinding {
            origin,
            callable_only: false,
            gap,
        })
    }

    /// `input.queryOptions.notify`, a read beside the executor when the property
    /// holds an options object. When it holds the executor itself, it is unread.
    pub(super) fn record_member_read(&mut self, expr: &Expression<'a>) -> bool {
        if super::body_options_build::record_built_member_read(self, expr) {
            return true;
        }
        let Some(member) = expr.get_member_expr() else {
            return false;
        };
        let Some(TrackedBinding {
            origin: origin @ ExecutorOrigin::ParamProp(..),
            callable_only: false,
            ..
        }) = resolve_tracked_expr(self, member.object())
        else {
            return false;
        };
        if member.static_property_name().is_none() {
            return false;
        }
        let span = expr.span();
        self.helper.effects.push(InventoryEffect::MemberRead {
            origin,
            call_span: (span.start, span.end),
        });
        true
    }
}
