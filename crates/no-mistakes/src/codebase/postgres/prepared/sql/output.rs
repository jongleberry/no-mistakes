use super::PreparedPostgresFacts;
use crate::codebase::postgres::ratchet::native::RatchetNativeFile;
use no_mistakes_postgres_engine::prepared::sql::Row;

pub(super) fn insert(out: &mut PreparedPostgresFacts, rows: Vec<Row<RatchetNativeFile>>) {
    for (path, schema, statements, write_plans, ratchet_file) in rows {
        if let Some(ratchet_file) = ratchet_file {
            out.ratchet_native_files.insert(path.clone(), ratchet_file);
        }
        if let Some(write_plans) = write_plans {
            out.explain_write_rollback.insert(path.clone(), write_plans);
        }
        if let Some(schema) = schema {
            out.schema.insert(path.clone(), schema);
        }
        if let Some(statements) = statements {
            out.statements.insert(path, statements);
        }
    }
}
