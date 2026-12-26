impl PreparedScope {
    /// The `dependencies`, `dependents`, `related` and `flow` reports that
    /// traverse the eager graph follow imports into skipped folders. Import-only
    /// `dependencies` reports already do so through the lazy graph.
    fn admit_skipped_imports_if_needed(&mut self) -> Result<()> {
        let mut needed = false;
        for request in &self.options.reports {
            needed |= match super::graph_direction(&request.report_type) {
                Some(direction) => {
                    let args = super::traverse_args(request, &self.options)?;
                    args.include_symbols
                        || !matches!(direction, Direction::Deps)
                        || !no_mistakes::codebase::dependencies::relationships_are_import_only(
                            &args.relationships,
                        )
                }
                None => request.report_type == "flow",
            };
        }
        if needed {
            self.traversal.admit_skipped_imports()?;
        }
        Ok(())
    }
}
