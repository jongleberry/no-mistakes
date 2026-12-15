use super::super::finding::star_finding_for_relation;
use super::super::{
    executed_unresolved_star, fragment_uncertainty, sql_finding, ExecutedStarContext,
};
use super::advice::{native_advisory, LineSpans};
use super::{StarEnv, StatementEvaluation, StatementSiteFinding};
use no_mistakes_postgres_sql::statements::{SqlFactSite, SqlStarProjectionFact};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::sync::Arc;

pub(super) struct PhysicalStarSite<'a> {
    pub(super) site: &'a SqlFactSite,
    pub(super) file: &'a str,
    pub(super) source: &'a Option<Arc<str>>,
}

pub(super) fn record_width_uncertainty<S: RuleSources>(
    env: &StarEnv<'_, S>,
    loc: &PhysicalStarSite<'_>,
    star: &SqlStarProjectionFact,
    relation: &str,
    returning: bool,
    evaluation: &mut StatementEvaluation,
) -> bool {
    if env
        .opts
        .policy
        .allows_whole_row(star.within_function.as_deref())
    {
        return false;
    }
    let kind = if returning { "RETURNING *" } else { "SELECT *" };
    let Some(detail) =
        fragment_uncertainty(env.catalog, relation, env.opts.policy.max_columns, kind)
    else {
        return false;
    };
    if !detail.starts_with("unknown-relation-width:") {
        return false;
    }
    emit_uncertainty(env, loc, star.line.max(1), returning, &detail, evaluation)
}

pub(super) fn record_star_uncertainty<S: RuleSources>(
    env: &StarEnv<'_, S>,
    loc: &PhysicalStarSite<'_>,
    line: usize,
    returning: bool,
    detail: &str,
    evaluation: &mut StatementEvaluation,
) {
    if !emit_uncertainty(env, loc, line, returning, detail, evaluation)
        && !env.is_native
        && env.file.variant_locations.is_some()
    {
        let subcheck = if returning {
            "returning-star"
        } else {
            "select-star"
        };
        evaluation.advisories.push(native_advisory(
            &env.opts.policy,
            loc.file,
            LineSpans::new(loc.source.as_deref().unwrap_or_default()).span(line),
            subcheck,
            detail,
        ));
    }
}

fn emit_uncertainty<S: RuleSources>(
    env: &StarEnv<'_, S>,
    loc: &PhysicalStarSite<'_>,
    line: usize,
    returning: bool,
    detail: &str,
    evaluation: &mut StatementEvaluation,
) -> bool {
    if env.is_native && env.opts.advise_unanalyzable {
        let subcheck = if returning {
            "returning-star"
        } else {
            "select-star"
        };
        evaluation.advisories.push(native_advisory(
            &env.opts.policy,
            loc.file,
            LineSpans::new(loc.source.as_deref().unwrap_or_default()).span(line),
            subcheck,
            detail,
        ));
    }
    if !env.opts.fail_unanalyzable {
        return false;
    }
    evaluation.findings.push(StatementSiteFinding {
        site: loc.site.clone(),
        source: loc.source.clone(),
        finding: sql_finding(loc.file, line, detail, "unanalyzable"),
        baseline_position: None,
    });
    true
}

pub(super) fn emit_resolved_star<S: RuleSources>(
    env: &StarEnv<'_, S>,
    loc: &PhysicalStarSite<'_>,
    star: &SqlStarProjectionFact,
    returning: bool,
    resolved_relation: &str,
    evaluation: &mut StatementEvaluation,
) {
    let (kind, verb) = if returning {
        ("RETURNING *", "returns")
    } else {
        ("SELECT *", "reads")
    };
    if let Some(finding) = star_finding_for_relation(
        loc.file,
        star.line,
        kind,
        verb,
        resolved_relation,
        &env.opts.policy,
        env.catalog,
    ) {
        evaluation.findings.push(StatementSiteFinding {
            site: loc.site.clone(),
            source: loc.source.clone(),
            finding,
            baseline_position: env
                .is_native
                .then_some((star.line.max(1), star.column.max(1))),
        });
        return;
    }
    let emitted =
        record_width_uncertainty(env, loc, star, resolved_relation, returning, evaluation);
    if !emitted && !env.is_native {
        if let Some(advisory) = executed_unresolved_star(
            &env.opts.policy,
            env.catalog,
            ExecutedStarContext {
                rel: loc.file,
                source: loc.source.as_deref(),
                returning,
                from_variant: env.file.variant_locations.is_some(),
            },
            star,
        ) {
            evaluation.advisories.push(advisory);
        }
    }
}
