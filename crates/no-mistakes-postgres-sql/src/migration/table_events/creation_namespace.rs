use crate::idents::{ident_key, relation_part_key};
use crate::types::SqlCreationNamespace;
use sqlparser::ast::{Expr, Statement, Value};

mod reapply;
mod reconcile;
mod set_config;
pub(in crate::migration) use reapply::reapply;
pub(in crate::migration) use reconcile::remap_ops;
pub(crate) use reconcile::{SearchPathOp, SearchPathOpKind};

#[derive(Default)]
pub(in crate::migration) struct CreationNamespace {
    session: SqlCreationNamespace,
    transaction: Option<Transaction>,
    changed: bool,
    implicit_depth: usize,
    procedural_body: bool,
}

struct Transaction {
    initial: SqlCreationNamespace,
    local: Option<SqlCreationNamespace>,
    savepoints: Vec<Savepoint>,
    implicit: bool,
}

struct Savepoint {
    name: String,
    session: SqlCreationNamespace,
    local: Option<SqlCreationNamespace>,
}

impl CreationNamespace {
    pub(in crate::migration) fn from_initial(
        session: Option<&SqlCreationNamespace>,
        procedural_body: bool,
    ) -> Self {
        Self {
            session: session.cloned().unwrap_or_default(),
            changed: session.is_some(),
            procedural_body,
            ..Self::default()
        }
    }

    pub(in crate::migration) fn active_search_path(&self) -> Option<SqlCreationNamespace> {
        self.changed.then(|| self.at_create())
    }

    pub(in crate::migration) fn at_create(&self) -> SqlCreationNamespace {
        self.transaction
            .as_ref()
            .and_then(|tx| tx.local.as_ref())
            .unwrap_or(&self.session)
            .clone()
    }

    pub(in crate::migration) fn observe_record(
        &mut self,
        statement: &Statement,
        source_order: Vec<usize>,
        position: (usize, usize),
        recorded: &mut Vec<SearchPathOp>,
    ) -> bool {
        let mut changed = false;
        for kind in reconcile::parse_ops(statement, self.procedural_body) {
            changed |= self.apply_op(&kind);
            recorded.push(SearchPathOp {
                source_order: source_order.clone(),
                position,
                kind,
            });
        }
        changed
    }

    pub(in crate::migration) fn apply_op(&mut self, kind: &SearchPathOpKind) -> bool {
        let changed = match kind {
            SearchPathOpKind::Assign { schema, local } => {
                if *local {
                    if let Some(tx) = self.transaction.as_mut() {
                        tx.local = Some(schema.clone());
                        true
                    } else {
                        false
                    }
                } else {
                    self.assign(schema.clone());
                    true
                }
            }
            SearchPathOpKind::Begin | SearchPathOpKind::ImplicitBegin => {
                let implicit = matches!(kind, SearchPathOpKind::ImplicitBegin);
                self.implicit_depth += usize::from(implicit);
                self.transaction.get_or_insert_with(|| Transaction {
                    initial: self.session.clone(),
                    local: None,
                    savepoints: Vec::new(),
                    implicit,
                });
                false
            }
            SearchPathOpKind::ImplicitEnd => {
                self.implicit_depth = self.implicit_depth.saturating_sub(1);
                self.implicit_depth == 0
                    && self.transaction.as_ref().is_some_and(|tx| tx.implicit)
                    && self.end_tx(false, false)
            }
            SearchPathOpKind::Commit { chain } => self.end_tx(false, *chain),
            SearchPathOpKind::Rollback { chain } => self.end_tx(true, *chain),
            SearchPathOpKind::Savepoint(name) => {
                if let Some(tx) = self.transaction.as_mut() {
                    tx.savepoints.push(Savepoint {
                        name: name.clone(),
                        session: self.session.clone(),
                        local: tx.local.clone(),
                    });
                }
                false
            }
            SearchPathOpKind::ReleaseSavepoint(name) => {
                self.savepoint(name, false);
                false
            }
            SearchPathOpKind::RollbackToSavepoint(name) => {
                let before = self.at_create();
                if !self.savepoint(name, true) {
                    self.assign(SqlCreationNamespace::Unresolved);
                }
                before != self.at_create()
            }
        };
        self.changed |= changed;
        changed
    }

    fn end_tx(&mut self, rollback: bool, chain: bool) -> bool {
        let before = self.at_create();
        if let Some(tx) = self.transaction.take() {
            if rollback {
                self.session = tx.initial;
            }
            if chain || (tx.implicit && self.implicit_depth > 0) {
                self.transaction = Some(Transaction {
                    initial: self.session.clone(),
                    local: None,
                    savepoints: Vec::new(),
                    implicit: tx.implicit,
                });
            }
        }
        before != self.at_create()
    }

    fn savepoint(&mut self, name: &str, rollback: bool) -> bool {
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
            Value::SingleQuotedString(s) | Value::EscapedStringLiteral(s)
                if !s.is_empty() && !s.contains('$') =>
            {
                Some(relation_part_key(s))
            }
            Value::DollarQuotedString(q) if !q.value.is_empty() && !q.value.contains('$') => {
                Some(relation_part_key(&q.value))
            }
            _ => None,
        },
        _ => None,
    }
}
