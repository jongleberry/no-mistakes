//! `.map(pure).join(literal)` over closed arrays, evaluated as one string.
use super::super::unwrap_ts_wrappers;
use super::{root, Ctx, Val, Vals};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::derived_arrays::expression_values;
use oxc_ast::ast::{
    AccessorProperty, Argument, CallExpression, Expression, Program, PropertyDefinition,
    VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

pub(in crate::embedded::walk) type ConstStrings = crate::fx::FxHashMap<String, String>;
pub(in crate::embedded::walk) type ConstObjects = crate::fx::FxHashMap<String, Val>;
#[derive(Clone, Copy)]
pub(in crate::embedded::walk) struct JoinEnv<'a> {
    pub(in crate::embedded::walk) strings: &'a ConstStrings,
    pub(in crate::embedded::walk) objects: &'a ConstObjects,
    pub(in crate::embedded::walk) object_shadowed: bool,
}
/// `receiver.map(pure).join('sep')` over closed arrays, as one closed string.
pub(in crate::embedded::walk) fn join_text<'a>(
    call: &CallExpression<'_>,
    vals: &'a Vals,
    env: JoinEnv<'a>,
    source: &'a str,
    shadowed: &'a dyn Fn(&str) -> bool,
) -> Option<String> {
    eval_join(call, vals, env, source, shadowed).map(|(_, text)| text)
}
fn eval_join<'a>(
    call: &CallExpression<'_>,
    vals: &'a Vals,
    env: JoinEnv<'a>,
    source: &'a str,
    shadowed: &'a dyn Fn(&str) -> bool,
) -> Option<(Ctx<'a>, String)> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || call.optional || member.property.name != "join" {
        return None;
    }
    let [Argument::StringLiteral(separator)] = call.arguments.as_slice() else {
        return None;
    };
    if let root::Root::Name(id) = root::root(&member.object)? {
        if shadowed(id.name.as_str()) {
            return None;
        }
    }
    let ctx = Ctx::new(vals, source)
        .with_const_strings(env.strings)
        .with_const_objects(env.objects)
        .with_object_shadowed(env.object_shadowed)
        .with_shadowed(shadowed);
    let values = expression_values(&member.object, &ctx).ok()?;
    if values.len() > 64 {
        return None;
    }
    let parts = values
        .iter()
        .map(|v| match v {
            Val::Str(t) => Some(t.as_str()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let text = parts.join(&js_literal(separator));
    (text.len() <= 4096).then_some((ctx, text))
}

pub(in super::super) enum ModuleEvent<'a> {
    Candidate(u32),
    PureJoin(Ctx<'a>, u32),
}
type OnEvent<'b> = &'b mut dyn FnMut(ModuleEvent<'_>, Option<&mut Vals>, JoinEnv<'_>);
pub(in super::super) fn walk_module_order<'a>(
    program: &'a Program<'a>,
    source: &'a str,
    vals: &mut Vals,
    safe_objects: &ConstObjects,
    object_shadowed: bool,
    on_event: OnEvent<'_>,
) {
    let mut scan = ModuleOrder {
        source,
        vals,
        const_strings: ConstStrings::default(),
        const_objects: ConstObjects::default(),
        safe_objects,
        object_shadowed,
        on_event,
        scopes: Vec::new(),
        deferred_depth: 0,
    };
    scan.visit_program(program);
}

struct ModuleOrder<'a, 'b> {
    source: &'a str,
    vals: &'b mut Vals,
    const_strings: ConstStrings,
    const_objects: ConstObjects,
    safe_objects: &'b ConstObjects,
    object_shadowed: bool,
    on_event: OnEvent<'b>,
    scopes: Vec<FxHashSet<String>>,
    deferred_depth: usize,
}

impl<'a> Visit<'a> for ModuleOrder<'a, '_> {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        if self.deferred_depth > 0 || (!self.scopes.is_empty() && flags.is_function()) {
            self.deferred_depth += 1;
        }
        self.scopes.push(FxHashSet::default());
    }
    fn leave_scope(&mut self) {
        self.scopes.pop();
        self.deferred_depth = self.deferred_depth.saturating_sub(1);
    }
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if self.deferred_depth == 0 {
            if self.scopes.len() == 1 && decl.kind.is_const() {
                for item in &decl.declarations {
                    super::super::arrays::consts::maybe_record_const_string(
                        item,
                        &mut self.const_strings,
                    );
                    if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &item.id {
                        if let Some(val) = self.safe_objects.get(id.name.as_str()) {
                            self.const_objects.insert(id.name.to_string(), val.clone());
                        }
                    }
                }
            } else if self.scopes.len() > 1 {
                if let Some(scope) = self.scopes.last_mut() {
                    for item in &decl.declarations {
                        crate::embedded::walk::resolve::for_each_bound_name(&item.id, &mut |n| {
                            scope.insert(n.to_owned());
                        });
                    }
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if self.deferred_depth == 0 && self.scopes.len() == 1 {
            if let Some(init) = decl.init.as_ref().map(unwrap_ts_wrappers) {
                let env = JoinEnv {
                    strings: &self.const_strings,
                    objects: &self.const_objects,
                    object_shadowed: self.object_shadowed,
                };
                (self.on_event)(
                    ModuleEvent::Candidate(init.span().start),
                    Some(self.vals),
                    env,
                );
            }
        }
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.visit_decorators(&prop.decorators);
        self.visit_property_key(&prop.key);
        if let Some(value) = prop.value.as_ref().filter(|_| prop.r#static) {
            self.visit_expression(value);
        }
    }
    fn visit_accessor_property(&mut self, prop: &AccessorProperty<'a>) {
        self.visit_decorators(&prop.decorators);
        self.visit_property_key(&prop.key);
        if let Some(value) = prop.value.as_ref().filter(|_| prop.r#static) {
            self.visit_expression(value);
        }
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.deferred_depth > 0 {
            return;
        }
        let scopes = &self.scopes;
        let is_shadowed = |name: &str| scopes.iter().skip(1).any(|scope| scope.contains(name));
        let env = JoinEnv {
            strings: &self.const_strings,
            objects: &self.const_objects,
            object_shadowed: self.object_shadowed || is_shadowed("Object"),
        };
        if let Some((ctx, _)) = eval_join(call, self.vals, env, self.source, &is_shadowed) {
            (self.on_event)(ModuleEvent::PureJoin(ctx, call.span.end), None, env);
        }
        walk::walk_call_expression(self, call);
    }
}
