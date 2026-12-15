use super::{Context, Statement};

impl Context<'_, '_> {
    pub(in crate::source) fn restore(&self, statement: &mut Statement) -> Result<(), String> {
        self.recursive_views
            .validate(statement)
            .map_err(|error| error.to_string())?;
        self.recursive_views.restore(statement);
        crate::parse::fetch_expression::restore(statement, self.fetch);
        Ok(())
    }
}
