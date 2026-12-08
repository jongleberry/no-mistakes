use super::{ParsedTrigger, TriggerEvent, TriggerTiming};
use no_mistakes_postgres_sql::{idents::ident_key, SchemaTrigger};
use sqlparser::ast::{DataType, Expr, TriggerEvent as AstEvent, TriggerPeriod};

impl ParsedTrigger {
    pub(in crate::catalog) fn from_schema(trigger: &SchemaTrigger) -> Option<Self> {
        let ast = trigger.syntax();
        let timing = match ast.period? {
            TriggerPeriod::Before => TriggerTiming::Before,
            TriggerPeriod::After => TriggerTiming::After,
            TriggerPeriod::InsteadOf => TriggerTiming::InsteadOf,
            TriggerPeriod::For => return None,
        };
        let mut events = Vec::with_capacity(ast.events.len());
        let mut update_columns = Vec::new();
        for event in &ast.events {
            events.push(match event {
                AstEvent::Insert => TriggerEvent::Insert,
                AstEvent::Update(columns) => {
                    update_columns.extend(columns.iter().map(ident_key));
                    TriggerEvent::Update
                }
                AstEvent::Delete => TriggerEvent::Delete,
                AstEvent::Truncate => TriggerEvent::Truncate,
            });
        }
        let function_desc = &ast.exec_body.as_ref()?.func_desc;
        let arguments = function_desc
            .args
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|arg| {
                let DataType::Custom(name, _) = &arg.data_type else {
                    return None;
                };
                let [part] = name.0.as_slice() else {
                    return None;
                };
                let ident = part.as_ident()?;
                match ident.quote_style {
                    Some('\'') | Some('"') => Some(ident.value.clone()),
                    None => Some(ident.value.to_ascii_lowercase()),
                    _ => None,
                }
            })
            .collect::<Option<Vec<_>>>()?;
        let when = ast.condition.as_ref().map(|expr| match expr {
            Expr::Nested(inner) => inner.to_string(),
            other => other.to_string(),
        });
        Some(Self {
            timing,
            events,
            update_columns,
            for_each_row: trigger.row_level,
            function_schema: Some(trigger.function.schema.clone()),
            function: trigger.function.name.clone(),
            function_identity: super::super::names::normalize_table_name(
                &function_desc.name.to_string(),
            ),
            arguments,
            when,
        })
    }
}
