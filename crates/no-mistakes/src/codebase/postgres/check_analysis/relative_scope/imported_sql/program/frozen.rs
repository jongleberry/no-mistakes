use super::frame::{helper_program, Frame};
use super::{Filled, Shared};
use crate::codebase::postgres::{
    Callee, Callees, EmbeddedSqlOptions, ImportedSite, RecoveredSql, Ret, SiteArg, SiteKind,
};
use std::path::{Path, PathBuf};

/// Expand a proven frozen identifier, a builder's `.text` field, or a scalar
/// record's parameterized member.
pub(super) fn member<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    profile: usize,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<Filled> {
    let field = site.member.as_deref()?;
    let (origin, local) = shared.find(from, &site.local, None)?;
    let program = helper_program(shared, options, &origin, &local)?;
    if field == "text" && program.frozen_key.is_none() && site.kind == SiteKind::PlainClause {
        return builder_text_member(shared, profile, options, from, site);
    }
    if origin == from {
        return None;
    }
    let Some(index) = program.frozen_key else {
        return (site.kind == SiteKind::ParameterizedMember
            && program.scalar_member(field, &site.args))
        .then(|| {
            let sql = crate::codebase::postgres::embedded::internal_bind(1);
            Filled {
                texts: vec![RecoveredSql {
                    origins: vec![0; sql.len()],
                    sql,
                    line: site.line,
                    positions: Vec::new(),
                    invocations: Default::default(),
                }],
                contributes_sql: false,
                replaces_base: false,
            }
        });
    };
    let entries: Vec<_> = match site.args.get(index)? {
        SiteArg::Literal(literal) => vec![program
            .frozen_entries
            .iter()
            .find(|entry| entry.key == literal.text)?],
        SiteArg::Scalar | SiteArg::ProvenScalar => program.frozen_entries.iter().collect(),
        _ => return None,
    };
    let mut texts = Vec::with_capacity(entries.len());
    for entry in entries {
        let sql = entry
            .fields
            .iter()
            .find(|field_value| field_value.name == field)?;
        texts.push(sql.sql.clone().with_source_file(&origin));
    }
    (!texts.is_empty()).then_some(Filled {
        texts,
        contributes_sql: true,
        replaces_base: false,
    })
}

fn builder_text_member<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    profile: usize,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<Filled> {
    let strict = shared.strict;
    let mut frame = Frame::new(shared, profile, options, from);
    let Callee::Done(outcomes) = frame.call(&site.local, &site.args, strict) else {
        return None;
    };
    let mut texts = Vec::new();
    for outcome in outcomes {
        let text = match outcome.ret {
            Ret::TextObj(text, _) | Ret::Sql(text) => text,
            _ => return None,
        };
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    (!texts.is_empty()).then_some(Filled {
        texts,
        contributes_sql: true,
        replaces_base: false,
    })
}
