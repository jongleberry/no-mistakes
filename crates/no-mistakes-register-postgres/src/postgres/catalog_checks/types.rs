pub(super) use no_mistakes_postgres_engine::catalog::checks::{Evidence, Projection, Scope};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::{collections::BTreeMap, sync::Arc};

pub(super) type Catalogs = BTreeMap<String, Arc<SchemaCatalog>>;
