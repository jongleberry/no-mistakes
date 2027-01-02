use super::{
    PostgresSqlDiagnostic, PostgresSqlFacts, PostgresSqlStatement, PostgresSqlStatementKind,
};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Inventory {
    file_name: Option<String>,
    tables: Vec<PostgresSqlStatement>,
    diagnostics: Vec<PostgresSqlDiagnostic>,
}

impl PostgresSqlFacts {
    /// Consume the source facts without walking generated SQL or replaying DDL.
    pub fn into_table_inventory(self) -> impl Serialize {
        Inventory {
            file_name: self.file_name,
            tables: self
                .statements
                .into_iter()
                .filter(|statement| {
                    matches!(
                        statement.facts,
                        PostgresSqlStatementKind::CreateTable {
                            as_query: false,
                            ..
                        }
                    )
                })
                .collect(),
            diagnostics: self.diagnostics,
        }
    }
}
