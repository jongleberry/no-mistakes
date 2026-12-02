use super::output_label;
use crate::idents::ident_key;
use sqlparser::ast::{
    Cte, ObjectName, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr,
    TableFactor, TableWithJoins,
};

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
    recursive: bool,
    parent: Option<&'a Ctes<'a>>,
}

impl Ctes<'_> {
    fn output(&self, name: &str) -> Option<SingleOutput> {
        let Some(index) = self
            .local
            .iter()
            .position(|cte| ident_key(&cte.alias.name) == name)
        else {
            return self.parent?.output(name);
        };
        if self.recursive {
            return None;
        }
        let cte = &self.local[index];
        let visible = Self {
            local: &self.local[..index],
            ..*self
        };
        single_output(&cte.query, Some(&visible)).map(|output| renamed(output, Some(&cte.alias)))
    }
}

fn single_output(query: &Query, parent: Option<&Ctes<'_>>) -> Option<SingleOutput> {
    let with = query.with.as_ref();
    let ctes = Ctes {
        local: with.map_or(&[], |with| &with.cte_tables),
        recursive: with.is_some_and(|with| with.recursive),
        parent,
    };
    single_body_output(&query.body, &ctes)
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
    match select.projection.as_slice() {
        [SelectItem::ExprWithAlias { alias, .. }] => Some(SingleOutput::Named(ident_key(alias))),
        [SelectItem::UnnamedExpr(expr)] => Some(
            output_label(expr, Some(ctes))
                .map_or(SingleOutput::Unnamed, |(name, _)| SingleOutput::Named(name)),
        ),
        [SelectItem::Wildcard(options)] if *options == Default::default() => {
            single_relation_label(select, None, ctes)
        }
        [SelectItem::QualifiedWildcard(
            SelectItemQualifiedWildcardKind::ObjectName(name),
            options,
        )] if *options == Default::default() => single_relation_label(select, Some(name), ctes),
        _ => None,
    }
}

fn single_relation_label(
    select: &Select,
    qualifier: Option<&ObjectName>,
    ctes: &Ctes<'_>,
) -> Option<SingleOutput> {
    let relation = if let Some(qualifier) = qualifier {
        let [part] = qualifier.0.as_slice() else {
            return None;
        };
        find_relation(&select.from, &ident_key(part.as_ident()?))?
    } else {
        let [TableWithJoins { relation, joins }] = select.from.as_slice() else {
            return None;
        };
        if !joins.is_empty() {
            return None;
        }
        relation
    };
    let (output, alias) = match relation {
        TableFactor::Derived {
            subquery, alias, ..
        } => (single_output(subquery, Some(ctes)), alias),
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            let [part] = name.0.as_slice() else {
                return None;
            };
            (ctes.output(&ident_key(part.as_ident()?)), alias)
        }
        _ => return None,
    };
    output.map(|output| renamed(output, alias.as_ref()))
}

fn renamed(output: SingleOutput, alias: Option<&sqlparser::ast::TableAlias>) -> SingleOutput {
    alias
        .and_then(|alias| alias.columns.first())
        .map_or(output, |column| {
            SingleOutput::Named(ident_key(&column.name))
        })
}

fn find_relation<'a>(chains: &'a [TableWithJoins], qualifier: &str) -> Option<&'a TableFactor> {
    chains
        .iter()
        .flat_map(|chain| {
            std::iter::once(&chain.relation).chain(chain.joins.iter().map(|join| &join.relation))
        })
        .find_map(|factor| match factor {
            TableFactor::Derived {
                alias: Some(alias), ..
            } if ident_key(&alias.name) == qualifier => Some(factor),
            TableFactor::Table {
                name,
                alias,
                args: None,
                ..
            } => {
                let named = alias
                    .as_ref()
                    .map(|alias| &alias.name)
                    .or_else(|| name.0.last().and_then(|part| part.as_ident()));
                named
                    .is_some_and(|name| ident_key(name) == qualifier)
                    .then_some(factor)
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias: None,
            } => find_relation(std::slice::from_ref(table_with_joins), qualifier),
            _ => None,
        })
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
