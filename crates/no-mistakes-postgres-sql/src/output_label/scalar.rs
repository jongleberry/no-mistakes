use super::{output_label, EnclosingColumnName};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Cte, Expr, Query, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
    TableWithJoins,
};

mod relation;
use relation::{renamed, single_relation_label};
pub(super) fn scalar_subquery(query: &Query, parent: Option<&Ctes<'_>>) -> Option<(String, bool)> {
    let SingleOutput::Named(label) = single_output(query, parent)? else {
        return None;
    };
    Some((label, true))
}

enum SingleOutput {
    Named(String),
    Unnamed,
}

pub(super) struct Ctes<'a> {
    local: &'a [Cte],
    relations: &'a [TableWithJoins],
    before: Option<&'a TableFactor>,
    external: Option<EnclosingColumnName<'a>>,
    recursive: bool,
    parent: Option<&'a Ctes<'a>>,
    active: Option<&'a ActiveCte<'a>>,
}

struct ActiveCte<'a> {
    definition: &'a Cte,
    previous: Option<&'a ActiveCte<'a>>,
}

impl<'a> Ctes<'a> {
    pub(super) fn for_from(
        relations: &'a [TableWithJoins],
        external: Option<EnclosingColumnName<'a>>,
    ) -> Self {
        Self {
            local: &[],
            relations,
            before: None,
            external,
            recursive: false,
            parent: None,
            active: None,
        }
    }

    fn output(&self, name: &str) -> Option<SingleOutput> {
        let (owner, (index, cte)) = std::iter::successors(Some(self), |scope| scope.parent)
            .find_map(|scope| {
                scope
                    .local
                    .iter()
                    .enumerate()
                    .find(|(_, cte)| ident_key(&cte.alias.name) == name)
                    .map(|entry| (scope, entry))
            })?;
        if std::iter::successors(self.active, |active| active.previous)
            .any(|active| std::ptr::eq(active.definition, cte))
        {
            return None;
        }
        let active = ActiveCte {
            definition: cte,
            previous: self.active,
        };
        let visible = Ctes {
            local: if owner.recursive {
                owner.local
            } else {
                &owner.local[..index]
            },
            relations: &[],
            before: None,
            active: Some(&active),
            ..*owner
        };
        single_output(&cte.query, Some(&visible)).map(|output| renamed(output, Some(&cte.alias)))
    }
}

fn query_scope<'a>(query: &'a Query, parent: Option<&'a Ctes<'a>>) -> Ctes<'a> {
    let with = query.with.as_ref();
    Ctes {
        local: with.map_or(&[], |with| &with.cte_tables),
        relations: &[],
        before: None,
        external: parent.and_then(|scope| scope.external),
        recursive: with.is_some_and(|with| with.recursive),
        parent,
        active: parent.and_then(|scope| scope.active),
    }
}

fn single_output(query: &Query, parent: Option<&Ctes<'_>>) -> Option<SingleOutput> {
    single_body_output(&query.body, &query_scope(query, parent))
}

pub(crate) fn query_projection_labels(query: &Query) -> Option<Vec<Option<String>>> {
    projection_labels(&query.body, &query_scope(query, None))
}

fn projection_labels(body: &SetExpr, ctes: &Ctes<'_>) -> Option<Vec<Option<String>>> {
    match body {
        SetExpr::Query(query) => {
            return projection_labels(&query.body, &query_scope(query, Some(ctes)))
        }
        SetExpr::SetOperation { left, .. } => return projection_labels(left, ctes),
        _ => {}
    }
    let select = body.as_select()?;
    let visible = Ctes {
        relations: &select.from,
        ..*ctes
    };
    select
        .projection
        .iter()
        .map(|item| {
            let (expr, alias) = match item {
                SelectItem::ExprWithAlias { expr, alias } => (expr, Some(alias)),
                SelectItem::UnnamedExpr(expr) => (expr, None),
                _ => return None,
            };
            if matches!(
                unwrap_expr(expr),
                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
            ) {
                return None;
            }
            Some(
                alias
                    .map(ident_key)
                    .or_else(|| output_label(expr, Some(&visible)).map(|(name, _)| name)),
            )
        })
        .collect()
}

fn single_body_output(body: &SetExpr, ctes: &Ctes<'_>) -> Option<SingleOutput> {
    match body {
        SetExpr::Query(query) => return single_output(query, Some(ctes)),
        SetExpr::SetOperation { left, .. } => return single_body_output(left, ctes),
        _ => {}
    }
    if let SetExpr::Values(values) = body {
        return values
            .rows
            .first()
            .is_some_and(|row| row.len() == 1)
            .then(|| SingleOutput::Named("column1".to_owned()));
    }
    let select = body.as_select()?;
    let visible = Ctes {
        relations: &select.from,
        ..*ctes
    };
    match select.projection.as_slice() {
        [SelectItem::ExprWithAlias { expr, .. } | SelectItem::UnnamedExpr(expr)]
            if matches!(
                unwrap_expr(expr),
                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
            ) =>
        {
            let qualifier = match unwrap_expr(expr) {
                Expr::QualifiedWildcard(name, _) => Some(name),
                _ => None,
            };
            single_relation_label(select, qualifier, &visible)
        }
        [SelectItem::ExprWithAlias { alias, .. }] => Some(SingleOutput::Named(ident_key(alias))),
        [SelectItem::UnnamedExpr(expr)] => Some(
            output_label(expr, Some(&visible))
                .map_or(SingleOutput::Unnamed, |(name, _)| SingleOutput::Named(name)),
        ),
        [SelectItem::Wildcard(options)] if *options == Default::default() => {
            single_relation_label(select, None, &visible)
        }
        [SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::ObjectName(name),
            options,
        )] if *options == Default::default() => single_relation_label(select, Some(name), &visible),
        _ => None,
    }
}

pub(crate) fn leftmost_output(mut body: &SetExpr) -> &SetExpr {
    loop {
        match body {
            SetExpr::Query(query) => body = &query.body,
            SetExpr::SetOperation { left, .. } => body = left,
            _ => return body,
        }
    }
}
