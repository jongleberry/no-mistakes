use super::super::writes::Mutation;
use super::Cause;

impl From<Mutation> for Cause {
    fn from(mutation: Mutation) -> Self {
        match mutation {
            Mutation::Write => Self::MutationWrite,
            Mutation::Call => Self::MutationCall,
        }
    }
}

#[derive(Debug)]
pub(crate) struct UnresolvedProjects(
    pub(in super::super) std::path::PathBuf,
    pub(in super::super) u32,
    pub(in super::super) Cause,
);

impl std::fmt::Display for UnresolvedProjects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let advice = self.2.advice();
        write!(
            f,
            "{}: cannot determine Playwright projects. {advice}",
            self.0.display()
        )
    }
}

impl std::error::Error for UnresolvedProjects {}

pub(super) fn list_or_directory_error(
    path: &std::path::Path,
    default_dir_unknown: bool,
    root_object: &oxc_ast::ast::ObjectExpression<'_>,
    bindings: &std::collections::BTreeMap<String, &oxc_ast::ast::Expression<'_>>,
    source: &str,
    lookup_info: Option<&super::super::ast_nav::ProjectsLookup<'_>>,
    invalidated: &std::collections::BTreeMap<String, Mutation>,
) -> anyhow::Error {
    let default_line = || super::super::ast_nav::projects_line(root_object, source);
    let (line, cause) = if default_dir_unknown {
        let mut dir_unresolved = None;
        super::super::ast_nav::lookup_skipping(
            root_object,
            bindings,
            "testDir",
            &Default::default(),
            &mut dir_unresolved,
        );
        let cause = dir_unresolved
            .and_then(|name| invalidated.get(name).copied())
            .map_or(Cause::Directory, Cause::from);
        (default_line(), cause)
    } else {
        match lookup_info {
            Some(super::super::ast_nav::ProjectsLookup::Binding(name)) => (
                default_line(),
                invalidated
                    .get(*name)
                    .copied()
                    .map_or(Cause::List, Cause::from),
            ),
            Some(super::super::ast_nav::ProjectsLookup::Override(binding, offset, cause)) => {
                if let Some(mutation) = binding.and_then(|name| invalidated.get(name).copied()) {
                    (default_line(), Cause::from(mutation))
                } else {
                    (super::super::ast_nav::source_line(source, *offset), *cause)
                }
            }
            None => (default_line(), Cause::List),
        }
    };
    UnresolvedProjects(path.to_owned(), line, cause).into()
}
