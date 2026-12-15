//! Shared migration decisions for generated-column catalogs. Each rule keeps
//! its own column payload and chooses which events are visible at a query.
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

mod create;
pub use create::{creation, creation_namespace, Creation, Guard};
mod moves;
pub use moves::{move_destination, move_table, move_target};

pub fn creates_temporary(event: &super::SqlTableSchemaEvent) -> bool {
    matches!(event, super::SqlTableSchemaEvent::Create { temporary, relation_key, .. }
        if *temporary || relation_key.starts_with("pg_temp."))
}

#[derive(Clone, Default)]
pub struct Identity {
    pub visible_by_bare: bool,
    pub on_commit_drop: bool,
    qualification: Option<SqlCreationNamespace>,
}

impl Identity {
    pub fn inferred(key: &str) -> Self {
        Self {
            qualification: (relation_suffix_key(key) == key)
                .then_some(SqlCreationNamespace::Ambient),
            ..Self::default()
        }
    }

    pub fn ambient(&self) -> bool {
        matches!(self.qualification, Some(SqlCreationNamespace::Ambient))
    }

    pub fn without_qualification(mut self) -> Self {
        self.qualification = None;
        self
    }

    pub fn ordered_path(&self) -> Option<&[String]> {
        match &self.qualification {
            Some(SqlCreationNamespace::Ordered(path)) => Some(path),
            _ => None,
        }
    }

    fn accepts(&self, schema: &str) -> bool {
        self.ambient()
            || matches!(&self.qualification,
            Some(SqlCreationNamespace::Ordered(path)) if path.iter().any(|s| relation_part_key(s) == schema))
    }
}

pub trait Relation {
    // A write catalog can identify a relation by its sole schema-qualified
    // candidate. Predicate evidence must stay attached to the original table.
    const RESOLVE_UNIQUE_SCHEMA: bool;
    fn definitely_present(&self) -> bool {
        true
    }
    fn identity(&self) -> &Identity;
    fn identity_mut(&mut self) -> &mut Identity;
}

pub fn mutation_key<'a, T: Relation>(
    tables: &BTreeMap<String, T>,
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
    key: &'a str,
) -> Option<Cow<'a, str>> {
    let Some(target) =
        SqlCreationNamespace::mutation_key(scope, key, declared, |name| tables.contains_key(name))
    else {
        // On the original ordered path the bare CREATE is the target.
        // Ambient lookup below could redirect it to an off-path namesake.
        let path = tables.get(key)?.identity().ordered_path()?;
        return matches!(scope, Some(SqlCreationNamespace::Ordered(schemas)) if schemas == path)
            .then_some(Cow::Borrowed(key));
    };
    if T::RESOLVE_UNIQUE_SCHEMA && target == key && relation_suffix_key(key) == key {
        let temp = format!("pg_temp.{key}");
        if tables.contains_key(&temp) {
            return Some(Cow::Owned(temp));
        }
        // An ambient CREATE already identifies the bare relation. An ordered
        // CREATE can still belong to a different schema after a path reset.
        if tables
            .get(key)
            .is_some_and(|table| table.identity().ambient())
        {
            return Some(target);
        }
        let mut qualified = tables
            .iter()
            .filter(|(name, _)| name.as_str() != key && relation_suffix_key(name) == key);
        if let Some((name, table)) = qualified.next() {
            // The ambient role schema can precede public. Neither historical
            // visibility nor a public namesake disambiguates competing schemas.
            if qualified.next().is_some() {
                return None;
            }
            if table.identity().visible_by_bare {
                return Some(Cow::Owned(name.clone()));
            }
        }
    }
    Some(target)
}

// Only promote an ambient entry after a qualified operation establishes its
// schema. A guarded ALTER of a missing peer must leave that entry untouched.
pub fn alter_key<T: Relation>(
    tables: &mut BTreeMap<String, T>,
    key: &str,
    guarded: bool,
) -> Option<String> {
    let bare = relation_suffix_key(key);
    if bare == key {
        let temp = format!("pg_temp.{key}");
        if tables.contains_key(&temp) {
            return Some(temp);
        }
        let public = format!("public.{key}");
        if tables.contains_key(key) {
            return Some(key.to_owned());
        }
        let mut candidates = tables
            .iter()
            .filter(|(name, _)| relation_suffix_key(name) == key);
        if let Some((name, table)) = candidates.next() {
            if candidates.next().is_some() {
                return None;
            }
            if T::RESOLVE_UNIQUE_SCHEMA || table.identity().visible_by_bare || name == &public {
                return Some(name.clone());
            }
        }
    } else if !tables.contains_key(key) && !key.starts_with("pg_temp.") {
        let schema = &key[..key.len() - bare.len() - 1];
        if let Some(table) = tables.get(bare) {
            let identity = table.identity();
            if identity.accepts(schema) && (!guarded || (schema == "public" && identity.ambient()))
            {
                let mut table = tables.remove(bare)?;
                let identity = table.identity_mut();
                identity.visible_by_bare |= schema == "public" || !identity.ambient();
                identity.qualification = None;
                tables.insert(key.to_owned(), table);
            }
        }
    }
    (!guarded || tables.contains_key(key)).then(|| key.to_owned())
}

pub fn drop_table<T: Relation>(
    tables: &mut BTreeMap<String, T>,
    key: &str,
    on_commit_only: bool,
    guarded: bool,
) -> Option<String> {
    let key = if on_commit_only {
        let temp = format!("pg_temp.{}", relation_suffix_key(key));
        tables
            .get(&temp)?
            .identity()
            .on_commit_drop
            .then_some(temp)?
    } else {
        alter_key(tables, key, guarded)?
    };
    tables.remove(&key);
    Some(key)
}

pub fn removed_columns<'a>(
    columns: &[String],
    cascade: bool,
    live: impl Iterator<Item = (&'a str, &'a [String])> + Clone,
) -> BTreeSet<String> {
    let mut removed: BTreeSet<_> = columns.iter().cloned().collect();
    if cascade {
        loop {
            let before = removed.len();
            for (name, dependencies) in live.clone() {
                if !removed.contains(name) && dependencies.iter().any(|arg| removed.contains(arg)) {
                    removed.insert(name.to_owned());
                }
            }
            if removed.len() == before {
                break;
            }
        }
    }
    removed
}
