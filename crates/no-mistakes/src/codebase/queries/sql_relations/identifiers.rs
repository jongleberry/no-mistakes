use super::PreparedSqlRelations;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::SqlIdentifierHelper;
use anyhow::{ensure, Result};
use no_mistakes_postgres_engine::TrustedSqlTag;

pub(super) fn parse(selector: &str) -> Result<SqlIdentifierHelper, String> {
    let invalid = || format!("invalid identifier helper `{selector}`: expected MODULE#NAME:INDEX");
    let (import, index) = selector.rsplit_once(':').ok_or_else(invalid)?;
    let (module, name) = import.rsplit_once('#').ok_or_else(invalid)?;
    Ok(SqlIdentifierHelper {
        module: module.to_owned(),
        name: name.to_owned(),
        argument_index: index.parse().map_err(|_| invalid())?,
    })
}

impl PreparedSqlRelations {
    pub fn configure_identifiers(
        &mut self,
        session: &AnalysisSession,
        path: Option<&std::path::Path>,
    ) -> Result<()> {
        // Reuse the source policy's cached load, including any discovery failure.
        match session.dataset(&self.root).source_config(path) {
            Ok(config) => self.add_identifiers(&config.sql_identifier_helpers),
            Err(error) if path.is_none() => {
                self.config_error = Some(format!(
                    "Configured SQL identifier helpers unavailable. Relations may be missing. {error:#}"
                ));
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    pub(super) fn add_identifiers(&mut self, helpers: &[SqlIdentifierHelper]) -> Result<()> {
        for helper in helpers {
            ensure!(
                !helper.module.trim().is_empty()
                    && oxc_syntax::identifier::is_identifier_name(&helper.name),
                "sqlIdentifierHelpers requires a nonempty module and an imported name"
            );
            let key = TrustedSqlTag {
                module: helper.module.clone(),
                name: helper.name.clone(),
            };
            let index = self
                .target
                .identifier_helpers
                .entry(key)
                .or_insert(helper.argument_index);
            ensure!(
                *index == helper.argument_index,
                "conflicting argumentIndex for {}#{}",
                helper.module,
                helper.name
            );
        }
        Ok(())
    }
}
