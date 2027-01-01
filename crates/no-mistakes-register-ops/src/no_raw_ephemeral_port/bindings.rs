use super::ast::member_property_is;
use no_mistakes_core::codebase::ts_source::{static_property_key_name, unwrap_ts_wrappers};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, IdentifierReference, SimpleAssignmentTarget,
    VariableDeclarator,
};
use oxc_ast::AstKind;
use oxc_semantic::{Scoping, Semantic, SymbolId};

pub(super) const MAX_DEPTH: u8 = 8;

pub(super) struct Bindings<'a, 's> {
    scoping: &'s Scoping,
    inits: FxHashMap<SymbolId, &'a Expression<'a>>,
    serve_sources: FxHashMap<SymbolId, &'a Expression<'a>>,
}

impl<'a, 's> Bindings<'a, 's> {
    pub(super) fn collect(semantic: &'s Semantic<'a>) -> Self {
        let scoping = semantic.scoping();
        let mut inits = FxHashMap::default();
        let mut serve_sources = FxHashMap::default();
        let mut mutated_objects = FxHashSet::default();
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::VariableDeclarator(decl) => {
                    record_declarator(decl, scoping, &mut inits, &mut serve_sources);
                }
                AstKind::AssignmentExpression(expr) => {
                    if let Some(symbol) = assigned_member_object(&expr.left)
                        .and_then(|ident| scoping.get_reference(ident.reference_id()).symbol_id())
                    {
                        mutated_objects.insert(symbol);
                    }
                }
                AstKind::UpdateExpression(expr) => {
                    if let Some(symbol) = simple_member_object(&expr.argument)
                        .and_then(|ident| scoping.get_reference(ident.reference_id()).symbol_id())
                    {
                        mutated_objects.insert(symbol);
                    }
                }
                _ => {}
            }
        }
        for symbol in mutated_objects {
            inits.remove(&symbol);
        }
        Self {
            scoping,
            inits,
            serve_sources,
        }
    }

    pub(super) fn resolve_init(
        &self,
        ident: &IdentifierReference<'_>,
    ) -> Option<&'a Expression<'a>> {
        let symbol = self
            .scoping
            .get_reference(ident.reference_id())
            .symbol_id()?;
        self.inits.get(&symbol).copied()
    }

    pub(super) fn is_bun_serve_callee(&self, callee: &Expression<'a>, depth: u8) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        let callee = unwrap_ts_wrappers(callee);
        if let Some(object) = member_property_is(callee, "serve") {
            return self.is_global_bun(object, depth + 1);
        }
        let Expression::Identifier(ident) = callee else {
            return false;
        };
        let Some(symbol) = self.scoping.get_reference(ident.reference_id()).symbol_id() else {
            return false;
        };
        if let Some(source) = self.serve_sources.get(&symbol) {
            return self.is_global_bun(source, depth + 1);
        }
        self.inits
            .get(&symbol)
            .is_some_and(|init| self.is_bun_serve_callee(init, depth + 1))
    }

    fn is_global_bun(&self, expr: &Expression<'a>, depth: u8) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expr);
        if let Expression::Identifier(ident) = expr {
            return match self.scoping.get_reference(ident.reference_id()).symbol_id() {
                None => ident.name.as_str() == "Bun",
                Some(symbol) => {
                    if self.scoping.symbol_flags(symbol).is_ambient()
                        && ident.name.as_str() == "Bun"
                    {
                        true
                    } else {
                        self.inits
                            .get(&symbol)
                            .is_some_and(|init| self.is_global_bun(init, depth + 1))
                    }
                }
            };
        }
        member_property_is(expr, "Bun").is_some_and(|object| self.is_global_this(object, depth + 1))
    }

    fn is_global_this(&self, expr: &Expression<'a>, depth: u8) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        let Expression::Identifier(ident) = unwrap_ts_wrappers(expr) else {
            return false;
        };
        match self.scoping.get_reference(ident.reference_id()).symbol_id() {
            None => ident.name.as_str() == "globalThis",
            Some(symbol) => self
                .inits
                .get(&symbol)
                .is_some_and(|init| self.is_global_this(init, depth + 1)),
        }
    }
}

fn record_declarator<'a>(
    decl: &'a VariableDeclarator<'a>,
    scoping: &Scoping,
    inits: &mut FxHashMap<SymbolId, &'a Expression<'a>>,
    serve_sources: &mut FxHashMap<SymbolId, &'a Expression<'a>>,
) {
    let Some(init) = &decl.init else {
        return;
    };
    match &decl.id {
        BindingPattern::BindingIdentifier(ident) => {
            if let Some(symbol) = ident
                .symbol_id
                .get()
                .filter(|&symbol| is_single_immutable_binding(scoping, symbol))
            {
                inits.insert(symbol, init);
            }
        }
        BindingPattern::ObjectPattern(object) => {
            for prop in &object.properties {
                if static_property_key_name(&prop.key).as_deref() != Some("serve") {
                    continue;
                }
                if let BindingPattern::BindingIdentifier(ident) = &prop.value {
                    if let Some(symbol) = ident
                        .symbol_id
                        .get()
                        .filter(|&symbol| is_single_immutable_binding(scoping, symbol))
                    {
                        serve_sources.insert(symbol, init);
                    }
                }
            }
        }
        _ => {}
    }
}

fn is_single_immutable_binding(scoping: &Scoping, symbol: SymbolId) -> bool {
    scoping.symbol_redeclarations(symbol).is_empty()
        && !scoping
            .get_resolved_references(symbol)
            .any(|reference| reference.is_write())
}

fn assigned_member_object<'a>(
    target: &'a AssignmentTarget<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    simple_member_object(target.as_simple_assignment_target()?)
}

fn simple_member_object<'a>(
    simple: &'a SimpleAssignmentTarget<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let object = match simple {
        SimpleAssignmentTarget::StaticMemberExpression(member) => &member.object,
        SimpleAssignmentTarget::ComputedMemberExpression(member) => &member.object,
        _ => return None,
    };
    match unwrap_ts_wrappers(object) {
        Expression::Identifier(ident) => Some(ident),
        _ => None,
    }
}
