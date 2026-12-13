use super::{
    expression_options, objects, project_options_inner, shared, ArrayExpression,
    ArrayExpressionElement, Ctx, ImportResolution, ObjectExpression, Options, Path, Program,
    Result,
};

// Nested imports and helper returns use the same vector projection. Preserve
// both an empty literal array and a missing entry through those projections
// until the caller can distinguish an empty spread from an opaque one.
#[derive(Clone, Default)]
pub(in crate::integration_tests::test_config::playwright) enum Entry {
    #[default]
    Project,
    Empty,
    Absent,
    Unresolved,
}

pub(in crate::integration_tests::test_config::playwright) fn resolve(
    program: &Program<'_>,
    object: &ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
) -> Result<(Vec<Options>, bool)> {
    let mut options = project_options_inner(program, object, source, path, resolver)?;
    let complete = !options.is_empty()
        && !options
            .iter()
            .any(|option| matches!(option.list_entry, Entry::Unresolved));
    options.retain(|option| matches!(option.list_entry, Entry::Project));
    if let Some(error) = options
        .iter_mut()
        .find_map(|option| option.directory_error.take())
    {
        anyhow::bail!(error);
    }
    Ok((options, complete))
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
                list_entry: Entry::Unresolved,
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
}

impl Selection {
    pub(super) fn accept(&mut self, projects: Option<Vec<Options>>) -> bool {
        let Some(options) = projects else {
            self.uncertain = true;
            return false;
        };
        if options
            .first()
            .is_some_and(|o| matches!(o.list_entry, Entry::Absent))
        {
            self.uncertain |= options.len() > 1;
            return false;
        }
        self.projects = Some(options);
        true
    }

    pub(super) fn finish(self) -> Vec<Options> {
        let mut projects = self.projects.unwrap_or_else(absent);
        if self.uncertain {
            projects.push(Options {
                list_entry: Entry::Unresolved,
                ..Default::default()
            });
        }
        projects
    }
}
