use super::{names, SchemaCatalog};

pub struct BuiltinRelation {
    pub name: &'static str,
    pub columns: &'static [&'static str],
    version_dependent_columns: &'static [&'static str],
}

impl BuiltinRelation {
    pub fn min_width(&self) -> usize {
        self.columns.len() - self.version_dependent_columns.len()
    }

    pub fn column_presence(&self, name: &str) -> Option<bool> {
        (!self.version_dependent_columns.contains(&name)).then(|| self.columns.contains(&name))
    }
}

impl SchemaCatalog {
    pub fn builtin_relation(&self, name: &str) -> Option<&'static BuiltinRelation> {
        let (schema, bare) = names::split_name(name);
        let relation = match bare.as_str() {
            "pg_class" => &PG_CLASS,
            "pg_inherits" => &PG_INHERITS,
            _ => return None,
        };
        match schema.as_deref() {
            Some("pg_catalog") if self.relation(name).is_none() => Some(relation),
            None if self.relation(name).is_none()
                && self.view_relation(name).is_none()
                && !self
                    .relation_fallback
                    .get_or_init(|| super::fallback::build(&self.model_tables))
                    .unique
                    .contains_key(&bare)
                && !self
                    .view_fallback
                    .get_or_init(|| super::fallback::build(&self.views))
                    .unique
                    .contains_key(&bare) =>
            {
                Some(relation)
            }
            _ => None,
        }
    }
}

// relallfrozen is absent on older supported servers, so the width is a range.
static PG_CLASS: BuiltinRelation = BuiltinRelation {
    name: "pg_catalog.pg_class",
    columns: &[
        "oid",
        "relname",
        "relnamespace",
        "reltype",
        "reloftype",
        "relowner",
        "relam",
        "relfilenode",
        "reltablespace",
        "relpages",
        "reltuples",
        "relallvisible",
        "relallfrozen",
        "reltoastrelid",
        "relhasindex",
        "relisshared",
        "relpersistence",
        "relkind",
        "relnatts",
        "relchecks",
        "relhasrules",
        "relhastriggers",
        "relhassubclass",
        "relrowsecurity",
        "relforcerowsecurity",
        "relispopulated",
        "relreplident",
        "relispartition",
        "relrewrite",
        "relfrozenxid",
        "relminmxid",
        "relacl",
        "reloptions",
        "relpartbound",
    ],
    version_dependent_columns: &["relallfrozen"],
};

static PG_INHERITS: BuiltinRelation = BuiltinRelation {
    name: "pg_catalog.pg_inherits",
    columns: &["inhrelid", "inhparent", "inhseqno", "inhdetachpending"],
    version_dependent_columns: &["inhdetachpending"],
};
