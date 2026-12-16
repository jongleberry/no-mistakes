//! PostgreSQL 18 output names are qualified-only. Resolve direct wildcards
//! before the statement, fragment and location collectors diverge.
use super::{output_aliases::aliases, prepare_counted, RowWildcards};
use crate::idents::ident_key;
use sqlparser::{
    ast::{
        FromTable, Ident, ObjectNamePart, OutputClause, SelectItem,
        SelectItemQualifiedWildcardKind, Spanned, Statement, TableFactor, TableObject,
        TableWithJoins, UpdateTableFromKind,
    },
    keywords::Keyword,
    tokenizer::{Location, Token, TokenWithSpan},
};
use std::collections::HashMap;

pub(crate) fn prepare(tokens: &mut Vec<TokenWithSpan>) -> RowWildcards {
    let outputs = Outputs::prepare(tokens);
    RowWildcards {
        outputs,
        ..prepare_counted(tokens, &mut 0)
    }
}

#[derive(Default)]
pub(super) struct Outputs {
    pub(super) active: bool,
    names: HashMap<Location, [String; 2]>,
}

impl Outputs {
    pub(super) fn prepare(tokens: &mut Vec<TokenWithSpan>) -> Self {
        let mut outputs = Self::default();
        let mut remove = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            if !super::keyword(&token.token, Keyword::RETURNING) {
                continue;
            }
            let tail = &tokens[i + 1..];
            let Some(first) = tail
                .iter()
                .position(|t| !matches!(t.token, Token::Whitespace(_)))
            else {
                continue;
            };
            outputs.active = true;
            if super::keyword(&tail[first].token, Keyword::WITH) {
                if let Some((end, location, names)) = aliases(&tail[first..]) {
                    outputs.names.insert(location, names);
                    let start = i + 1 + first;
                    remove.push(start..start + end);
                }
            }
        }
        for range in remove.into_iter().rev() {
            tokens.drain(range);
        }
        outputs
    }

    pub(super) fn bind(&self, statement: &mut Statement) {
        let (target, items, peers) = match statement {
            Statement::Insert(insert) => {
                let TableObject::TableName(name) = &insert.table else {
                    return;
                };
                let target = insert
                    .table_alias
                    .as_ref()
                    .map(|a| &a.alias)
                    .or_else(|| name.0.last()?.as_ident());
                (target, insert.returning.as_mut(), &[][..])
            }
            Statement::Update(update) => {
                let from = match &update.from {
                    Some(UpdateTableFromKind::BeforeSet(t) | UpdateTableFromKind::AfterSet(t)) => {
                        t.as_slice()
                    }
                    None => &[],
                };
                (
                    target_name(&update.table.relation),
                    update.returning.as_mut(),
                    from,
                )
            }
            Statement::Delete(delete) => {
                let (FromTable::WithFromKeyword(t) | FromTable::WithoutKeyword(t)) = &delete.from;
                (
                    t.first().and_then(|t| target_name(&t.relation)),
                    delete.returning.as_mut(),
                    delete.using.as_deref().unwrap_or_default(),
                )
            }
            Statement::Merge(merge) => {
                if let (Some(target), Some(OutputClause::Returning { select_items, .. })) =
                    (target_name(&merge.table), &mut merge.output)
                {
                    self.resolve(target, select_items, |key| visible(&merge.source, key));
                }
                return;
            }
            _ => return,
        };
        if let (Some(target), Some(items)) = (target, items) {
            self.resolve(target, items, |key| {
                peers.iter().any(|table| exposes(table, key))
            });
        }
    }

    fn resolve(&self, target: &Ident, items: &mut [SelectItem], shadowed: impl Fn(&str) -> bool) {
        let Some(first) = items.first() else {
            return;
        };
        let names = self.names.get(&first.span().start);
        for item in items {
            let SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                options,
            ) = item
            else {
                continue;
            };
            let [ObjectNamePart::Identifier(id)] = name.0.as_mut_slice() else {
                continue;
            };
            let key = ident_key(id);
            if target.value == crate::star_projection::SYNTHETIC_TARGET {
                // Default names still need the outer peer scope. Only an
                // explicit output alias proves the enclosing mutation here.
                if names.is_some_and(|names| {
                    names
                        .iter()
                        .zip(["old", "new"])
                        .any(|(alias, default)| alias == &key && alias != default)
                }) {
                    options.wildcard_token.0.span.start = id.span.start;
                    *item = SelectItem::Wildcard(std::mem::take(options));
                }
            } else if names.map_or_else(
                || matches!(key.as_str(), "old" | "new"),
                |names| names.contains(&key),
            ) && !shadowed(&key)
            {
                // Keep the original qualifier span for source locations.
                id.value.clone_from(&target.value);
                id.quote_style = target.quote_style;
            }
        }
    }
}

fn target_name(factor: &TableFactor) -> Option<&Ident> {
    let TableFactor::Table { name, alias, .. } = factor else {
        return None;
    };
    alias
        .as_ref()
        .map(|a| &a.name)
        .or_else(|| name.0.last()?.as_ident())
}

fn exposes(table: &TableWithJoins, key: &str) -> bool {
    visible(&table.relation, key) || table.joins.iter().any(|join| visible(&join.relation, key))
}

fn visible(factor: &TableFactor, key: &str) -> bool {
    match factor {
        TableFactor::Table { .. } => target_name(factor).is_none_or(|id| ident_key(id) == key),
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } => exposes(table_with_joins, key),
        TableFactor::NestedJoin {
            alias: Some(alias), ..
        }
        | TableFactor::Derived {
            alias: Some(alias), ..
        }
        | TableFactor::UNNEST {
            alias: Some(alias), ..
        }
        | TableFactor::XmlTable {
            alias: Some(alias), ..
        }
        | TableFactor::JsonTable {
            alias: Some(alias), ..
        }
        | TableFactor::TableFunction {
            alias: Some(alias), ..
        }
        | TableFactor::Function {
            alias: Some(alias), ..
        } => ident_key(&alias.name) == key,
        TableFactor::Derived { alias: None, .. } | TableFactor::UNNEST { alias: None, .. } => false,
        _ => true,
    }
}
