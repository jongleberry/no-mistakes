use super::super::{
    evaluate::{CallSpan, ExecutionEvents},
    FailedSqlSources,
};
use super::output::{prefix, projected_sql};
use super::{output, ProjectedCalls, Value};
use no_mistakes_postgres_sql::annotation::sql_requires_query_annotation;
use std::path::PathBuf;
pub struct CallUpdate {
    pub path: PathBuf,
    pub span: CallSpan,
    pub value: Option<String>,
    pub proven_prefix: bool,
}

pub type SourceEvents =
    std::collections::BTreeMap<(PathBuf, CallSpan), Vec<(bool, FailedSqlSources)>>;

pub struct Projection {
    pub calls: Vec<CallUpdate>,
    pub executed: ProjectedCalls,
    pub failures: std::collections::BTreeMap<PathBuf, FailedSqlSources>,
    pub fact_failures: std::collections::BTreeMap<(PathBuf, CallSpan), FailedSqlSources>,
}

pub fn reduce(events: ExecutionEvents, collect_executed: bool) -> Projection {
    reduce_with_sources(events, collect_executed, SourceEvents::new())
}

pub fn reduce_with_sources(
    events: ExecutionEvents,
    collect_executed: bool,
    mut sources: SourceEvents,
) -> Projection {
    let mut projection = Projection {
        calls: Vec::new(),
        executed: ProjectedCalls::new(),
        failures: Default::default(),
        fact_failures: Default::default(),
    };
    for ((path, span), events) in events {
        // An exported helper can be called both locally with known SQL and
        // externally with an unknown argument. The annotation rule keeps
        // its contextual preference; executed SQL must include every
        // reachable invocation before it certifies a complete statement.
        let contextual = !collect_executed && events.iter().any(|(generic, _)| !generic);
        // An external invocation with unknown arguments still proves the same
        // static prefix when its own value is a proven safe prefix.
        let all_invocations = !contextual
            || events.iter().all(|(generic, value)| {
                !generic || prefix(value).is_some_and(|text| !sql_requires_query_annotation(&text))
            });
        if !sources.is_empty() {
            let failures = sources
                .remove(&(path.clone(), span))
                .into_iter()
                .flatten()
                .filter(|(generic, _)| !contextual || !generic)
                .flat_map(|(_, paths)| paths)
                .collect::<FailedSqlSources>();
            if !failures.is_empty() {
                projection
                    .fact_failures
                    .insert((path.clone(), span), failures);
            }
        }
        let mut values = events
            .into_iter()
            .filter(|(generic, _)| !contextual || !generic)
            .map(|(_, value)| value)
            .collect::<Vec<_>>();
        let deferred = |value: &Value| matches!(value, Value::Failure(reason) if *reason == output::DEFERRED_REASON);
        if values.iter().any(|value| !deferred(value)) {
            values.retain(|value| !deferred(value));
        }
        if values
            .iter()
            .all(|value| matches!(value, Value::Unsupported) || deferred(value))
        {
            // Legacy lexical SQL facts remain authoritative where this
            // additive helper projection does not model the scope.
            continue;
        }
        if collect_executed {
            let mut alternatives = Vec::new();
            let mut reason = None;
            for value in &values {
                if let Some(candidates) = projected_sql(value) {
                    for candidate in candidates {
                        if !candidate.complete && !candidate.only_value_placeholders {
                            reason = Some("unresolved-sql-fragment");
                            break;
                        }
                        if !alternatives.contains(&candidate) {
                            alternatives.push(candidate);
                            if alternatives.len() > super::super::super::MAX_EMBEDDED_SQL_VARIANTS {
                                reason = Some("variant-limit");
                                break;
                            }
                        }
                    }
                } else {
                    reason = Some(output::incomplete_reason(value));
                    break;
                }
            }
            projection
                .executed
                .insert((path.clone(), span), reason.map_or(Ok(alternatives), Err));
        }
        let values = values.iter().map(prefix).collect::<Vec<_>>();
        let proven_prefix = all_invocations && values.iter().all(Option::is_some);
        // Every analyzable invocation must satisfy the rule. One favorable
        // callback callsite must never hide another unannotated/opaque one.
        let value = values
            .iter()
            .flatten()
            .find(|value| sql_requires_query_annotation(value))
            .cloned()
            .or_else(|| {
                if values.iter().any(Option::is_none) {
                    None
                } else {
                    values.into_iter().flatten().next()
                }
            });
        projection.calls.push(CallUpdate {
            path,
            span,
            value,
            proven_prefix,
        });
    }
    projection
}
