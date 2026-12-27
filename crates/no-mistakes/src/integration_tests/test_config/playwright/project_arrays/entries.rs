use super::{
    expression_options, objects, project_options_inner, shared, ArrayExpression,
    ArrayExpressionElement, Ctx, ImportResolution, ObjectExpression, Options, Path, Program,
    Result,
};
use crate::codebase::playwright_hooks::UnresolvedPlaywrightCause;

pub(super) type UnresolvedSite = (u32, UnresolvedPlaywrightCause);

// Nested imports and helper returns use the same vector projection. Preserve
// both an empty literal array and a missing entry through those projections
// until the caller can distinguish an empty spread from an opaque one.
#[derive(Clone, Default)]
pub(in crate::integration_tests::test_config::playwright) enum Entry {
    #[default]
    Project,
    Empty,
    Absent,
    // An opaque item can add projects without replacing its siblings.
    Addition,
    Unresolved(Option<UnresolvedSite>),
}

pub(in crate::integration_tests::test_config::playwright) fn resolve(
    program: &Program<'_>,
    object: &ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
) -> Result<(Vec<Options>, Option<UnresolvedSite>, bool)> {
    let mut options = project_options_inner(program, object, source, path, resolver)?;
    let mut specific = None;
    let mut generic = false;
    for option in &options {
        match option.list_entry {
            Entry::Unresolved(Some(site)) => {
                specific.get_or_insert(site);
            }
            Entry::Addition | Entry::Unresolved(None) => generic = true,
            _ => {}
        }
    }
    let unresolved = if generic || options.is_empty() {
        Some((
            super::super::projects::project_line(object, source),
            UnresolvedPlaywrightCause::List,
        ))
    } else {
        specific
    };
    let declared_empty = options
        .iter()
        .any(|option| matches!(option.list_entry, Entry::Empty));
    let replacement = options
        .iter()
        .any(|option| matches!(option.list_entry, Entry::Unresolved(_)));
    options.retain(|option| matches!(option.list_entry, Entry::Project));
    let empty = declared_empty && options.is_empty();
    Ok((options, unresolved, empty || replacement))
}

pub(in crate::integration_tests::test_config::playwright) fn array_options(
    projects: &ArrayExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let mut options = Vec::new();
    if projects.elements.is_empty() {
        options.push(Options {
            list_entry: Entry::Empty,
            ..Default::default()
        });
    }
    for element in &projects.elements {
        let start = options.len();
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            options.extend(expression_options(&spread.argument, ctx)?);
        } else if let Some(expression) = element.as_expression() {
            if !shared::is_array_expression_reference(expression, &ctx.bindings) {
                options.extend(objects::expression_object_options(expression, ctx)?);
            }
        }
        if options.len() == start {
            options.push(Options {
                list_entry: Entry::Addition,
                ..Default::default()
            });
        }
    }
    Ok(options)
}

// A known object without a list leaves earlier projects intact. An opaque
// spread might override them, so retain the candidates and the uncertainty.
pub(super) fn absent() -> Vec<Options> {
    vec![Options {
        list_entry: Entry::Absent,
        ..Default::default()
    }]
}

#[derive(Default)]
pub(super) struct Selection {
    projects: Option<Vec<Options>>,
    uncertain: bool,
    override_site: Option<UnresolvedSite>,
}

impl Selection {
    pub(super) fn accept(
        &mut self,
        projects: Option<Vec<Options>>,
        site: Option<UnresolvedSite>,
    ) -> bool {
        let Some(options) = projects else {
            self.uncertain = true;
            if self.override_site.is_none() {
                self.override_site = site;
            }
            return false;
        };
        if options
            .first()
            .is_some_and(|o| matches!(o.list_entry, Entry::Absent))
        {
            self.uncertain |= options.len() > 1;
            if options.len() > 1 && self.override_site.is_none() {
                self.override_site = site;
            }
            return false;
        }
        self.projects = Some(options);
        true
    }

    pub(super) fn finish(self) -> Vec<Options> {
        let has_projects = self.projects.is_some();
        let mut projects = self.projects.unwrap_or_else(absent);
        if self.uncertain {
            let list_unresolved = projects.is_empty()
                || projects
                    .iter()
                    .any(|o| matches!(o.list_entry, Entry::Addition | Entry::Unresolved(_)));
            let site = if list_unresolved {
                None
            } else {
                self.override_site.map(|(line, cause)| {
                    let cause = match (has_projects, cause) {
                        (false, UnresolvedPlaywrightCause::SpreadOverride) => {
                            UnresolvedPlaywrightCause::RootSpread
                        }
                        (false, UnresolvedPlaywrightCause::ComputedKey) => {
                            UnresolvedPlaywrightCause::RootComputedKey
                        }
                        (_, cause) => cause,
                    };
                    (line, cause)
                })
            };
            projects.push(Options {
                list_entry: Entry::Unresolved(site),
                ..Default::default()
            });
        }
        projects
    }
}
