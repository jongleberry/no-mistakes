use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::types::SqlCreationNamespace;
use sqlparser::ast::{ContextModifier, DiscardObject, Expr, Reset, Set, Statement, Value};

#[derive(Default)]
pub(in crate::migration) struct CreationNamespace {
    session: SqlCreationNamespace,
    transaction: Option<Transaction>,
}

struct Transaction {
    initial: SqlCreationNamespace,
    local: Option<SqlCreationNamespace>,
    savepoints: Vec<Savepoint>,
}

struct Savepoint {
    name: String,
    session: SqlCreationNamespace,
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
                    [value] => schema_value(value).map_or(
                        SqlCreationNamespace::Unresolved,
                        SqlCreationNamespace::Single,
                    ),
                    [] => SqlCreationNamespace::Unresolved,
                    values => values
                        .iter()
                        .map(schema_value)
                        .collect::<Option<Vec<_>>>()
                        .map_or(
                            SqlCreationNamespace::Unresolved,
                            SqlCreationNamespace::Ordered,
                        ),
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
            Statement::Discard {
                object_type: DiscardObject::ALL,
            } => {
                self.assign(SqlCreationNamespace::Ambient);
            }
            Statement::StartTransaction { .. } => {
                self.transaction.get_or_insert_with(|| Transaction {
                    initial: self.session.clone(),
                    local: None,
                    savepoints: Vec::new(),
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
                            savepoints: Vec::new(),
                        });
                    }
                }
                return before != self.at_create();
            }
            Statement::Savepoint { name } => {
                if let Some(tx) = self.transaction.as_mut() {
                    tx.savepoints.push(Savepoint {
                        name: ident_key(name),
                        session: self.session.clone(),
                        local: tx.local.clone(),
                    });
                }
                return false;
            }
            Statement::ReleaseSavepoint { name } => {
                self.savepoint(ident_key(name), false);
                return false;
            }
            Statement::Rollback {
                savepoint: Some(name),
                ..
            } => {
                let before = self.at_create();
                if !self.savepoint(ident_key(name), true) {
                    self.assign(SqlCreationNamespace::Unresolved);
                }
                return before != self.at_create();
            }
            _ => return false,
        }
        true
    }

    fn savepoint(&mut self, name: String, rollback: bool) -> bool {
        let Some(tx) = self.transaction.as_mut() else {
            return false;
        };
        let Some(index) = tx.savepoints.iter().rposition(|saved| saved.name == name) else {
            return false;
        };
        if rollback {
            let saved = &tx.savepoints[index];
            self.session = saved.session.clone();
            tx.local = saved.local.clone();
        }
        tx.savepoints.truncate(index + usize::from(rollback));
        true
    }

    fn assign(&mut self, schema: SqlCreationNamespace) {
        self.session = schema;
        if let Some(tx) = self.transaction.as_mut() {
            tx.local = None;
        }
    }
}

fn schema_value(value: &Expr) -> Option<String> {
    match value {
        Expr::Identifier(ident) if ident.value != "$user" => {
            Some(relation_part_key(&ident_key(ident)))
        }
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(value) if !value.is_empty() && !value.contains('$') => {
                Some(relation_part_key(value))
            }
            _ => None,
        },
        _ => None,
    }
}
