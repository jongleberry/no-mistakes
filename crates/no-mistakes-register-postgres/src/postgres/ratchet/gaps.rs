use crate::postgres::sql_identifier_syntax::{Input, SqlCall};
use no_mistakes_core::codebase::{
    check_facts::CheckFactMap,
    postgres_analysis::{options::EmbeddedSqlOptions, SqlGapSite},
};
use std::path::Path;

pub(crate) fn record_baseline_sql_gap<'a>(
    facts: &CheckFactMap,
    path: &Path,
    span: (u32, u32),
    line: u32,
    profile: (&EmbeddedSqlOptions, bool),
    sql: impl IntoIterator<Item = &'a str>,
) {
    record_baseline_sql_gap_with_exemption(facts, path, span, line, profile, sql, None);
}

pub(crate) fn record_baseline_sql_gap_with_exemption<'a>(
    facts: &CheckFactMap,
    path: &Path,
    span: (u32, u32),
    line: u32,
    (profile, low_effort): (&EmbeddedSqlOptions, bool),
    sql: impl IntoIterator<Item = &'a str>,
    exemption: Option<String>,
) {
    record_sql_gap_profile(
        facts,
        path,
        span,
        line,
        no_mistakes_core::check_ratchet::profile_id(profile, low_effort),
        sql,
        exemption,
    );
}

pub(crate) fn record_annotation_head_gap<'a>(
    facts: &CheckFactMap,
    path: &Path,
    span: (u32, u32),
    line: u32,
    profile: &EmbeddedSqlOptions,
    sql: impl IntoIterator<Item = &'a str>,
) {
    record_sql_gap_profile(
        facts,
        path,
        span,
        line,
        no_mistakes_core::check_ratchet::annotation_head_profile_id(profile),
        sql,
        None,
    );
}

fn record_sql_gap_profile<'a>(
    facts: &CheckFactMap,
    path: &Path,
    span: (u32, u32),
    line: u32,
    profile: String,
    sql: impl IntoIterator<Item = &'a str>,
    exemption: Option<String>,
) {
    let Some(sink) = &facts.baseline_sql_gaps else {
        return;
    };
    let prefixes: std::collections::BTreeSet<_> = sql
        .into_iter()
        .map(super::fingerprint::sql_fingerprint)
        .collect();
    let mut file = sink.gaps.entry(path.to_path_buf()).or_default();
    let site = file.entry(span).or_insert_with(|| SqlGapSite::new(line));
    site.line = site.line.min(line.max(1) as usize);
    site.prefixes.extend(prefixes);
    site.analysis_profiles.insert(profile);
    if let Some(reason) = exemption {
        if site
            .exemption
            .as_ref()
            .is_none_or(|previous| reason < *previous)
        {
            site.exemption = Some(reason);
        }
    } else {
        site.has_unexempted_producer = true;
    }
}

pub(crate) fn record_low_sql_gap(
    facts: &CheckFactMap,
    path: &Path,
    call: &SqlCall,
    profile: &EmbeddedSqlOptions,
) {
    match &call.input {
        Input::Sql { text, .. } => {
            record_baseline_sql_gap(
                facts,
                path,
                call.span,
                call.line,
                (profile, true),
                [text.as_str()],
            );
        }
        Input::Recovered(proof) => record_baseline_sql_gap(
            facts,
            path,
            call.span,
            call.line,
            (profile, true),
            proof.alternatives.iter().map(|sql| sql.sql.as_str()),
        ),
        Input::Reference(_) | Input::Unknown => {
            record_baseline_sql_gap(facts, path, call.span, call.line, (profile, true), []);
        }
    }
}

#[cfg(test)]
mod tests;
