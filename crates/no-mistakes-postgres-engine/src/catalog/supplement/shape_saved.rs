use super::{build, load, merge, shape, CatalogSupplement};
use crate::catalog::snapshot::Snapshot;
use crate::catalog::{CatalogCoverage, SchemaCatalog};
use anyhow::Result;
use no_mistakes_postgres_sql::SchemaState;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::path::Path;

/// Ordering-coverage evidence a saved catalog supplies for the tables it lists.
/// Ordering snapshots never prove absence, so they cannot join conflict
/// reconciliation; they fill replayed tables whose shape replay could not prove.
pub struct OrderingEvidence {
    snapshot: Snapshot,
    catalog: SchemaCatalog,
}

impl OrderingEvidence {
    pub fn catalog(&self) -> &SchemaCatalog {
        &self.catalog
    }

    pub(in crate::catalog) fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
}

/// Shape projection inputs loaded from a saved catalog file. Complete catalogs
/// reconcile as supplements; ordering catalogs load as partial table evidence.
pub enum SavedShapeEvidence {
    Supplement(Box<CatalogSupplement>),
    Ordering(Box<OrderingEvidence>),
}

pub fn load_saved_shape_evidence(
    state: &SchemaState,
    schema: Option<&str>,
    root: &Path,
    raw_path: &str,
    sources: &dyn SourceAccess,
) -> Result<SavedShapeEvidence> {
    let (path, source, locations) = load::read_snapshot(root, raw_path, sources)?;
    let reference = path.display().to_string();
    if source.coverage == CatalogCoverage::Ordering {
        // Ordering rows contribute only when the snapshot schema matches the
        // replayed relation's schema, so a scoped replay can never use a
        // snapshot of another schema. Surface the same incompatible-supplement
        // warning a complete catalog would raise instead of silently ignoring
        // the catalog the user supplied.
        anyhow::ensure!(
            schema.is_none_or(|expected| source.schema.as_deref() == Some(expected)),
            "schema catalog {reference} has incompatible coverage or schema scope; regenerate it with `no-mistakes postgres catalog`"
        );
        let mut catalog = build::from_snapshot(&reference, source.clone())?;
        catalog.locations = locations;
        return Ok(SavedShapeEvidence::Ordering(Box::new(OrderingEvidence {
            snapshot: source,
            catalog,
        })));
    }
    let supplement = merge::merge(state, schema, reference, source, locations)?;
    Ok(SavedShapeEvidence::Supplement(Box::new(supplement)))
}

pub fn ordering_shape_projection(
    state: &SchemaState,
    schema: Option<&str>,
    ordering: &OrderingEvidence,
) -> Result<SchemaCatalog> {
    shape::migration_ordering_shape_projection(state, schema, ordering)
}
