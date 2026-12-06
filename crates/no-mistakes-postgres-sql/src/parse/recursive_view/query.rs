//! PostgreSQL recursive views are an implicit WITH RECURSIVE query. Build that
//! AST around the parsed body without reading, tokenizing or parsing again.
use crate::select_ast::select_from_relation;
use sqlparser::ast::{
    helpers::attached_token::AttachedToken, CreateView, Cte, Expr, ObjectName, Query, SelectItem,
    TableAlias, TableAliasColumnDef, With,
};

pub(super) fn wrap(view: &mut CreateView) {
    let name = crate::idents::object_name_ident(&view.name)
        .expect("parsed view name has an identifier")
        .clone();
    let columns = view
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect::<Vec<_>>();
    let outer = Box::new(Query {
        with: None,
        body: Box::new(select_from_relation(
            ObjectName::from(vec![name.clone()]),
            columns
                .iter()
                .cloned()
                .map(|name| SelectItem::UnnamedExpr(Expr::Identifier(name)))
                .collect(),
        )),
        order_by: None,
        limit_clause: None,
        fetch: None,
        locks: vec![],
        for_clause: None,
        settings: None,
        format_clause: None,
        pipe_operators: vec![],
    });
    let body = std::mem::replace(&mut view.query, outer);
    view.query.with = Some(With {
        with_token: AttachedToken::empty(),
        recursive: true,
        cte_tables: vec![Cte {
            alias: TableAlias {
                explicit: false,
                name,
                columns: columns
                    .into_iter()
                    .map(|name| TableAliasColumnDef {
                        name,
                        data_type: None,
                    })
                    .collect(),
                at: None,
            },
            query: body,
            from: None,
            materialized: None,
            closing_paren_token: AttachedToken::empty(),
        }],
    });
}
