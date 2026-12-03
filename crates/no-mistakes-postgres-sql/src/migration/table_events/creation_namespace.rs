use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::types::SqlCreationNamespace;
use sqlparser::ast::{ContextModifier, Expr, Reset, Set, Statement, Value};

#[derive(Default)]
pub(in crate::migration) struct CreationNamespace {
    session: SqlCreationNamespace,
    transaction: Option<Transaction>,
}

struct Transaction {
    initial: SqlCreationNamespace,
    local: Option<SqlCreationNamespace>,
}

impl CreationNamespace {
    pub(in crate::migration) fn at_create(&self) -> SqlCreationNamespace {
        self.transaction
            .as_ref()
            .and_then(|tx| tx.local.as_ref())
            .unwrap_or(&self.session)
            .clone()
    }

    pub(in crate::migration) fn observe(&mut self, statement: &Statement) -> bool {
        match statement {
            Statement::Set(Set::SingleAssignment {
                variable,
                values,
                scope,
                ..
            }) if object_name_identity(variable) == "search_path" => {
                let schema = match values.as_slice() {
                    [Expr::Identifier(ident)]
                        if ident.quote_style.is_none()
                            && ident.value.eq_ignore_ascii_case("default") =>
                    {
                        SqlCreationNamespace::Ambient
                    }
                    [Expr::Identifier(ident)] if ident.value != "$user" => {
                        SqlCreationNamespace::Single(relation_part_key(&ident_key(ident)))
                    }
                    [Expr::Value(value)] => match &value.value {
                        Value::SingleQuotedString(value)
                            if !value.is_empty() && !value.contains('$') =>
                        {
                            SqlCreationNamespace::Single(relation_part_key(value))
                        }
                        _ => SqlCreationNamespace::Unresolved,
                    },
                    _ => SqlCreationNamespace::Unresolved,
                };
                if *scope == Some(ContextModifier::Local) {
                    if let Some(tx) = self.transaction.as_mut() {
                        tx.local = Some(schema);
                    } else {
                        return false;
                    }
                } else {
                    self.assign(schema);
                }
            }
            Statement::Reset(reset)
                if matches!(&reset.reset, Reset::ALL)
                    || matches!(&reset.reset, Reset::ConfigurationParameter(name)
                        if object_name_identity(name) == "search_path") =>
            {
                self.assign(SqlCreationNamespace::Ambient);
            }
            Statement::StartTransaction { .. } => {
                self.transaction.get_or_insert_with(|| Transaction {
                    initial: self.session.clone(),
                    local: None,
                });
                return false;
            }
            Statement::Commit { chain, .. }
            | Statement::Rollback {
                chain,
                savepoint: None,
                ..
            } => {
                let before = self.at_create();
                if let Some(tx) = self.transaction.take() {
                    if matches!(statement, Statement::Rollback { .. }) {
                        self.session = tx.initial;
                    }
                    if *chain {
                        self.transaction = Some(Transaction {
                            initial: self.session.clone(),
                            local: None,
                        });
                    }
                }
                return before != self.at_create();
            }
            Statement::Rollback {
                savepoint: Some(_), ..
            } => self.assign(SqlCreationNamespace::Unresolved),
            _ => return false,
        }
        true
    }

    fn assign(&mut self, schema: SqlCreationNamespace) {
        self.session = schema;
        if let Some(tx) = self.transaction.as_mut() {
            tx.local = None;
        }
    }
}
