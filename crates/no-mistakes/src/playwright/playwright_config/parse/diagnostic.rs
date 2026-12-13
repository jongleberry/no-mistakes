use super::super::writes::Mutation;

#[derive(Debug)]
pub(super) enum Cause {
    List,
    Directory,
    Mutation(Mutation),
    Merged,
}

#[derive(Debug)]
pub(crate) struct UnresolvedProjects(
    pub(super) std::path::PathBuf,
    pub(in super::super) u32,
    pub(super) Cause,
);

impl std::fmt::Display for UnresolvedProjects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let advice = match self.2 {
            Cause::List => "Use an inline array of project objects.",
            Cause::Directory => "The effective testDir is unknown. Set a literal testDir after any spreads or computed keys.",
            Cause::Mutation(Mutation::Write) => "A write can change the exported config. Set the final values in its initializer and remove later writes.",
            Cause::Mutation(Mutation::Call) => "A call may mutate the exported config. Keep the config and its project settings out of calls that can change them.",
            Cause::Merged => "Later config arguments can override project settings. Combine them into one config object with explicit final values.",
        };
        write!(
            f,
            "{}: cannot determine Playwright projects. {advice}",
            self.0.display()
        )
    }
}

impl std::error::Error for UnresolvedProjects {}
