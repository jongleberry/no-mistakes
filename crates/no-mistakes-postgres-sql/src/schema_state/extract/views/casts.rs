use super::ViewQueryEvidence;
use crate::erased_visit_mut::VisitMutErased;
use crate::idents::ident_key;
use crate::schema_state::SchemaView;
use crate::usage::SqlCatalogUsage;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Value, VisitorMut,
};
use std::ops::ControlFlow;

impl ViewQueryEvidence {
    /// PostgreSQL resolves a type name applied to one unknown string as a
    /// conversion before implicit routine coercions. Only recognize the built-in
    /// text type, whose catalog routines have no exact unknown input.
    pub fn has_routine_reads(&mut self, view: &SchemaView) -> bool {
        if self.usage.functions.is_empty() {
            return false;
        }
        if view
            .function_candidates
            .iter()
            .any(|key| key.schema == "pg_catalog" && key.name == "text")
        {
            return true;
        }
        let mut casts = TextCasts(false);
        let _ = self.query.visit_mut_erased(&mut casts);
        !casts.0
            || !SqlCatalogUsage::collect_query(&self.query)
                .functions
                .is_empty()
    }
}

struct TextCasts(bool);

impl VisitorMut for TextCasts {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        if let Expr::Function(call) = expr {
            if let Some(literal) = text_literal(call) {
                *expr = literal.clone();
                self.0 = true;
            }
        }
        ControlFlow::Continue(())
    }
}

fn text_literal(call: &Function) -> Option<&Expr> {
    let [schema, name] = call.name.0.as_slice() else {
        return None;
    };
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    let [FunctionArg::Unnamed(FunctionArgExpr::Expr(literal))] = args.args.as_slice() else {
        return None;
    };
    (ident_key(schema.as_ident()?) == "pg_catalog"
        && ident_key(name.as_ident()?) == "text"
        && matches!(literal, Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
        && args.duplicate_treatment.is_none()
        && args.clauses.is_empty()
        && matches!(call.parameters, FunctionArguments::None)
        && call.filter.is_none()
        && call.over.is_none()
        && call.within_group.is_empty()
        && call.null_treatment.is_none()
        && !call.uses_odbc_syntax)
        .then_some(literal)
}
