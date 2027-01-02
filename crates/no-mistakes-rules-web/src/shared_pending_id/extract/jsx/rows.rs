//! Scope row symbols to the callback body, including local renderers used before declaration.
use super::super::expr::extract_row_key;
use super::{symbol_of, unwrap_expr, JsxWalker, RowKey};
use no_mistakes_core::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, JSXOpeningElement,
    ObjectProperty, Statement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};

fn callback<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::StaticMemberExpression(m) = unwrap_expr(&call.callee) else {
        return None;
    };
    if !matches!(m.property.name.as_str(), "map" | "flatMap") {
        return None;
    }
    call.arguments.first()?.as_expression().map(unwrap_expr)
}

struct Named<'s> {
    scoping: &'s Scoping,
    names: FxHashSet<SymbolId>,
}
impl<'a> Visit<'a> for Named<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(id) = callback(call).and_then(|e| symbol_of(e, self.scoping)) {
            self.names.insert(id);
        }
        walk::walk_call_expression(self, call);
    }
}
pub(super) fn named_callbacks(stmts: &[Statement<'_>], scoping: &Scoping) -> FxHashSet<SymbolId> {
    let mut collector = Named {
        scoping,
        names: FxHashSet::default(),
    };
    for stmt in stmts {
        collector.visit_statement(stmt);
    }
    collector.names
}

impl JsxWalker<'_> {
    pub(super) fn resolve_inline_keys(
        &self,
        handler: &mut crate::shared_pending_id::facts::HandlerFact,
    ) {
        for set in &mut handler.sets {
            if let Some(key) = &mut set.row_key {
                self.expand_alias(key);
            }
        }
    }

    pub(super) fn row_key(&self, expr: &Expression<'_>) -> Option<RowKey> {
        let mut key = extract_row_key(expr, self.scoping)?;
        self.expand_alias(&mut key);
        Some(key)
    }

    fn expand_alias(&self, key: &mut RowKey) {
        if let RowKey::Path(root, props) = key {
            if let Some(RowKey::Path(base, prefix)) = self.key_aliases.get(root) {
                root.clone_from(base);
                props.splice(..0, prefix.iter().cloned());
            }
        }
    }

    pub(super) fn repeated(&self, key: &RowKey) -> bool {
        match key {
            RowKey::Path(root, _) => self.rows.contains(root),
            RowKey::Unknown => !self.rows.is_empty(),
            RowKey::Literal(_) => false,
        }
    }
    fn bind(&mut self, pattern: &BindingPattern<'_>) {
        self.rows.extend(
            pattern
                .get_binding_identifiers()
                .into_iter()
                .map(|id| format!("sym:{}", id.symbol_id().index())),
        );
    }
    fn params(&mut self, params: &FormalParameters<'_>) {
        if let Some(p) = params.items.first() {
            self.bind(&p.pattern);
        }
    }
    fn renderer(&mut self, e: &Expression<'_>) {
        match unwrap_expr(e) {
            Expression::ArrowFunctionExpression(a) => self.params(&a.params),
            Expression::FunctionExpression(f) => self.params(&f.params),
            _ => {}
        }
    }
}
impl<'a> Visit<'a> for JsxWalker<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        let len = self.rows.len();
        if let Statement::FunctionDeclaration(f) = stmt {
            if f.id
                .as_ref()
                .is_some_and(|id| self.named.contains(&id.symbol_id()))
            {
                self.params(&f.params);
            }
            walk::walk_statement(self, stmt);
            self.rows.truncate(len);
        } else {
            walk::walk_statement(self, stmt);
        }
    }
    fn visit_object_property(&mut self, prop: &ObjectProperty<'a>) {
        let len = self.rows.len();
        let old = self.cell;
        if prop
            .key
            .static_name()
            .is_some_and(|k| k.as_str() == Some("cell"))
        {
            self.renderer(&prop.value);
            // A table library controls repetition, so the renderer alone cannot prove it.
            self.cell = true;
        }
        walk::walk_object_property(self, prop);
        self.cell = old;
        self.rows.truncate(len);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let len = self.rows.len();
        if let Some(cb) = callback(call) {
            self.renderer(cb);
        }
        walk::walk_call_expression(self, call);
        self.rows.truncate(len);
    }
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        let len = self.rows.len();
        if let Some(init) = &decl.init {
            if let Some(key) = self.row_key(init).filter(|key| self.repeated(key)) {
                self.bind(&decl.id);
                if let BindingPattern::BindingIdentifier(id) = &decl.id {
                    self.key_aliases
                        .insert(format!("sym:{}", id.symbol_id().index()), key);
                }
            }
            if let BindingPattern::BindingIdentifier(id) = &decl.id {
                if self.named.contains(&id.symbol_id()) {
                    self.renderer(init);
                }
                let eq_row = self.extract_eq_rows(init);
                if !eq_row.is_empty() {
                    self.row_eq_aliases.insert(id.symbol_id(), eq_row);
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
        if matches!(&decl.id,BindingPattern::BindingIdentifier(id) if self.named.contains(&id.symbol_id()))
        {
            self.rows.truncate(len);
        }
    }
    fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
        self.inspect_opening(opening);
        oxc_ast_visit::walk::walk_jsx_opening_element(self, opening);
    }
}
