use super::{relation_suffix_key, BTreeMap, Identity, Relation, SqlCreationNamespace};

pub(crate) enum Guard {
    Apply,
    Keep,
    // The predicate catalog tracks distinct schema peers. Writes require
    // proof that the guarded creation actually ran.
    Peer,
    PossibleAlias,
}

pub(crate) struct Creation {
    pub(crate) target: String,
    pub(crate) temporary: bool,
    pub(crate) identity: Identity,
    pub(crate) guard: Guard,
}

pub(crate) fn creation<T: Relation>(
    tables: &mut BTreeMap<String, T>,
    key: &str,
    namespace: &SqlCreationNamespace,
    declared: Option<&str>,
    temporary: bool,
    on_commit_drop: bool,
    guarded: bool,
) -> Creation {
    let bare = relation_suffix_key(key);
    let temporary = temporary || key.starts_with("pg_temp.");
    let schema = if temporary {
        Some("pg_temp")
    } else {
        namespace.schema(declared)
    };
    let target = match schema {
        Some(schema) if key == bare => format!("{schema}.{key}"),
        _ => key.to_owned(),
    };
    let guard = if guarded {
        guard(tables, &target, bare, namespace, temporary)
    } else {
        Guard::Apply
    };
    let mut qualification = (target == bare).then(|| namespace.clone());
    if !guarded && !temporary {
        exclude_occupied(tables, &target, bare, &mut qualification);
    }
    let identity = Identity {
        visible_by_bare: !temporary && key == bare && schema.is_some(),
        on_commit_drop: temporary && on_commit_drop,
        qualification,
    };
    Creation {
        target,
        temporary,
        identity,
        guard,
    }
}

fn guard<T: Relation>(
    tables: &BTreeMap<String, T>,
    target: &str,
    bare: &str,
    namespace: &SqlCreationNamespace,
    temporary: bool,
) -> Guard {
    if let Some(existing) = tables.get(target) {
        return if target != bare
            || (existing.identity().ambient() && matches!(namespace, SqlCreationNamespace::Ambient))
        {
            Guard::Keep
        } else {
            Guard::PossibleAlias
        };
    }
    if temporary {
        return Guard::Apply;
    }
    if target != bare {
        return match tables.get(bare) {
            Some(t) if target == format!("public.{bare}") && t.identity().ambient() => {
                Guard::PossibleAlias
            }
            Some(_) => Guard::Peer,
            None => Guard::Apply,
        };
    }
    let on_path = match namespace {
        SqlCreationNamespace::Ordered(path) => path
            .iter()
            .any(|schema| tables.contains_key(&format!("{schema}.{bare}"))),
        _ => tables.contains_key(&format!("public.{bare}")),
    };
    if on_path {
        Guard::PossibleAlias
    } else if tables.keys().any(|candidate| {
        !candidate.starts_with("pg_temp.") && relation_suffix_key(candidate) == bare
    }) {
        Guard::Peer
    } else {
        Guard::Apply
    }
}

// An ordered path by itself does not establish which schemas exist. A prior
// unconditional CREATE SCHEMA proves the first entry was available at CREATE.
pub(crate) fn creation_namespace<'a>(
    file: &super::super::SqlSchemaFileFacts,
    event: &super::super::SqlTableSchemaEvent,
    namespace: &'a SqlCreationNamespace,
) -> std::borrow::Cow<'a, SqlCreationNamespace> {
    use no_mistakes_postgres_sql::schema_state::SqlSchemaEventKind;
    use std::borrow::Cow;
    if let SqlCreationNamespace::Ordered(path) = namespace {
        if let Some(first) = path.first() {
            let known = file.schema_events.iter().any(|prior| {
                prior.source_order.as_slice() < event.source_order()
                    && matches!(&prior.kind, SqlSchemaEventKind::CreateSchema { name, conditional: false } if name == first)
                    && !file.statement_kinds.iter().any(|statement| {
                        // These facts carry lines but no schema identity. A same-line
                        // change can invalidate the proof too.
                        matches!(statement.kind.as_str(), "DROP SCHEMA" | "ALTER SCHEMA")
                            && (prior.execution_position().0..=event.execution_position().0).contains(&statement.line)
                    })
            });
            if known {
                return Cow::Owned(SqlCreationNamespace::Single(first.clone()));
            }
        }
    }
    Cow::Borrowed(namespace)
}

// Two successful unguarded CREATEs cannot occupy the same slot. Keep this
// evidence on the ordered identity even after the qualified peer is dropped.
fn exclude_occupied<T: Relation>(
    tables: &mut BTreeMap<String, T>,
    target: &str,
    bare: &str,
    qualification: &mut Option<SqlCreationNamespace>,
) {
    if let Some(SqlCreationNamespace::Ordered(path)) = qualification {
        path.retain(|schema| {
            !tables
                .get(&format!("{schema}.{bare}"))
                .is_some_and(Relation::definitely_present)
        });
    } else if target != bare {
        if let Some(entry) = tables.get_mut(bare) {
            if entry.definitely_present() {
                if let Some(SqlCreationNamespace::Ordered(path)) =
                    &mut entry.identity_mut().qualification
                {
                    path.retain(|schema| target != format!("{schema}.{bare}"));
                }
            }
        }
    }
}
