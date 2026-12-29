use crate::idents::{ident_key, unwrap_expr};
use crate::output_label::implicit_output_label;
use crate::schema_state::{
    call_arguments::count_star, ColumnTypeUncertainty, SchemaColumn, SchemaProvenance, SchemaState,
    SqlSchemaCreateView,
};
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, Value};
use std::collections::{BTreeMap, BTreeSet};
mod casts;
mod source;
use source::{Ctes, Source};

pub(super) fn replay(
    state: &SchemaState,
    query: Option<&Query>,
    create: &SqlSchemaCreateView,
    at: &SchemaProvenance,
    definition_proven: bool,
    known_path: bool,
) -> Option<Vec<SchemaColumn>> {
    if !definition_proven {
        return None;
    }
    let mut outputs = project(state, query?, &Ctes::default(), known_path)?;
    for (output, alias) in outputs.iter_mut().zip(&create.column_aliases) {
        output.name = ident_key(alias);
    }
    let mut names = BTreeSet::new();
    outputs
        .into_iter()
        .map(|output| names.insert(output.name.clone()).then(|| output.column(at)))
        .collect()
}

#[derive(Clone)]
struct Projected {
    name: String,
    kind: Option<OutputType>,
}

#[derive(Clone)]
struct Output {
    name: String,
    kind: OutputType,
}

#[derive(Clone)]
struct OutputType {
    statement_step: Option<usize>,
    data_type: String,
    catalog_builtin: bool,
    row_type: Option<super::RelationKey>,
    catalog_array: Option<String>,
    enum_type: Option<super::RelationKey>,
    domain_type: Option<String>,
    type_uncertainty: Option<ColumnTypeUncertainty>,
}

impl Output {
    fn column(self, provenance: &SchemaProvenance) -> SchemaColumn {
        SchemaColumn {
            statement_step: self.kind.statement_step,
            name: self.name,
            data_type: self.kind.data_type,
            catalog_array: self.kind.catalog_array,
            collation: None,
            catalog_text: false,
            catalog_builtin: self.kind.catalog_builtin,
            row_type: self.kind.row_type,
            enum_type: self.kind.enum_type,
            domain_type: self.kind.domain_type,
            generated_domain_casts: BTreeMap::new(),
            last_binding_change: None,
            type_uncertainty: self.kind.type_uncertainty,
            nullable: true,
            local_not_null: false,
            not_null_name: None,
            not_null_no_inherit: false,
            default_expression: None,
            default_ast: None,
            default_domain_casts: BTreeMap::new(),
            default_provenance: None,
            default_sequence: None,
            generated: None,
            generated_expression: None,
            generated_ast: None,
            generated_provenance: None,
            local: true,
            inheritance_count: 0,
            identity: None,
            comment: None,
            comment_provenance: None,
            comment_removed_at: None,
            possibly_displaced: false,
            copied_from_gap: false,
            comment_uncertain: None,
            provenance: provenance.clone(),
        }
    }
}

fn project(
    state: &SchemaState,
    query: &Query,
    outer: &Ctes<'_>,
    known_path: bool,
) -> Option<Vec<Output>> {
    project_query(state, query, outer, known_path)?
        .into_iter()
        .map(|column| {
            Some(Output {
                name: column.name,
                kind: column.kind?,
            })
        })
        .collect()
}

fn project_query(
    state: &SchemaState,
    query: &Query,
    outer: &Ctes<'_>,
    known_path: bool,
) -> Option<Vec<Projected>> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let mut ctes = Ctes {
        parent: Some(outer),
        ..Ctes::default()
    };
    if let Some(with) = &query.with {
        if with.recursive {
            return None;
        }
        for cte in &with.cte_tables {
            let mut columns = project_query(state, &cte.query, &ctes, known_path)?;
            for (output, alias) in columns.iter_mut().zip(&cte.alias.columns) {
                output.name = ident_key(&alias.name);
            }
            ctes.local.insert(ident_key(&cte.alias.name), columns);
        }
    }
    let source = match select.from.as_slice() {
        [] => None,
        [source] if source.joins.is_empty() => {
            Some(Source::resolve(state, &ctes, &source.relation)?)
        }
        _ => return None,
    };
    select
        .projection
        .iter()
        .map(|item| {
            let (expr, name) = match item {
                SelectItem::ExprWithAlias { expr, alias } => (expr, ident_key(alias)),
                SelectItem::UnnamedExpr(expr) => (expr, implicit_output_label(expr)?),
                _ => return None,
            };
            let kind = output_type(state, expr, source.as_ref(), known_path);
            Some(Projected { name, kind })
        })
        .collect()
}

fn output_type(
    state: &SchemaState,
    expr: &Expr,
    source: Option<&Source>,
    known_path: bool,
) -> Option<OutputType> {
    let expr = unwrap_expr(expr);
    let scalar = match expr {
        Expr::Identifier(name) => return source?.column(&[], name)?.kind.clone(),
        Expr::CompoundIdentifier(parts) => {
            let (name, qualifier) = parts.split_last()?;
            return source?.column(qualifier, name)?.kind.clone();
        }
        Expr::Cast { data_type, .. } => casts::builtin_type(state, data_type, known_path)?,
        Expr::Function(call) if count_star(call).is_some() => "bigint".to_string(),
        Expr::Value(value) => match &value.value {
            Value::Boolean(_) => "boolean".to_string(),
            Value::Number(number, _) if number.parse::<i32>().is_ok() => "integer".to_string(),
            Value::Number(number, _) if number.parse::<i64>().is_ok() => "bigint".to_string(),
            _ => return None,
        },
        _ => return None,
    };
    Some(OutputType {
        statement_step: None,
        data_type: scalar,
        catalog_builtin: true,
        row_type: None,
        catalog_array: None,
        enum_type: None,
        domain_type: None,
        type_uncertainty: None,
    })
}
