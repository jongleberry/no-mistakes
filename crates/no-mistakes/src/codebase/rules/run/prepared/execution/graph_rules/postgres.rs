use super::{fragment_escape, postgres_explain_write, postgres_held_client, Result, RuleFinding};
use crate::codebase::rules::rule_set::PostgresGraphRequest;

pub(in crate::codebase::rules) fn collect(
    postgres: PostgresGraphRequest<'_>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    let request = postgres.request;
    let session = postgres.session;
    fragment_escape::collect(
        request,
        postgres.prepared_graph,
        session,
        findings,
        advisories,
    )?;
    postgres_held_client::collect(request, session, findings, advisories, postgres.projection)?;
    postgres_explain_write::collect(request, session, findings, advisories, postgres.projection)
}
