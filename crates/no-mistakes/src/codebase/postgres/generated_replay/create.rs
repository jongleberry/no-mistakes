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
    tables: &BTreeMap<String, T>,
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
    let identity = Identity {
        visible_by_bare: !temporary && key == bare && schema.is_some(),
        on_commit_drop: temporary && on_commit_drop,
        qualification: (target == bare).then(|| namespace.clone()),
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
