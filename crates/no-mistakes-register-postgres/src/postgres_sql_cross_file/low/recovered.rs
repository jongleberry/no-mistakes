use no_mistakes_core::codebase::postgres::sql_identifier_syntax::Input;
pub(super) fn classify(
    input: &Input,
    rule_id: &str,
    file: &no_mistakes_core::codebase::check_facts::CheckFileFacts,
    application: &no_mistakes_core::codebase::postgres::sql_identifier_syntax::helper_recovery::ApplicationKey,
    span: (u32, u32),
) -> (Vec<String>, bool) {
    let Input::Sql { text, holes, .. } = input else {
        if let Input::Recovered(proof) = input {
            let alternatives = no_mistakes_core::codebase::postgres::sql_identifier_syntax::literal_projection::
                recovered_statements(file)
                .get(&(application.clone(), span));
            let invalid = alternatives
                .into_iter()
                .flat_map(|items| items.iter())
                .any(Result::is_err);
            return (
                Vec::new(),
                !proof.complete() || invalid || alternatives.is_none(),
            );
        }
        return (Vec::new(), true);
    };
    super::super::classify_sql(text, holes, rule_id)
}
