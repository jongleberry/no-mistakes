use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnresolvedPlaywrightCause {
    Import,
    Wrapper,
    List,
    Directory,
    SpreadOverride,
    RootSpread,
    ComputedKey,
    RootComputedKey,
    MutationWrite,
    MutationCall,
    Merged,
    HelperArguments,
    StorageState,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnresolvedPlaywrightProject {
    pub path: PathBuf,
    pub line: u32,
    pub cause: UnresolvedPlaywrightCause,
}

impl UnresolvedPlaywrightCause {
    pub const fn advice(self) -> &'static str {
        match self {
            Self::Import => {
                "The imported default config could not be resolved. Export the config object directly."
            }
            Self::Wrapper => {
                "A wrapper can change the config name. Export a named config directly or use Playwright’s defineConfig."
            }
            Self::StorageState => "Cannot determine the Playwright storageState path. Changes to that file may miss tests. Write the project’s use object inline. If it loads a state file, set use.storageState to its literal path after any spreads. Otherwise remove opaque spreads so the absence of a state file is visible.",
            Self::List => "Use an inline array of project objects.",
            Self::Directory => {
                "The effective testDir is unknown. Set a literal testDir after any spreads or computed keys."
            }
            Self::SpreadOverride => {
                "A spread after projects can override project selection or testDir. Replace the dynamic spread with static properties or explicit project objects."
            }
            Self::RootSpread => {
                "A dynamic spread can override project selection or testDir. Replace the dynamic spread with static properties or explicit project objects."
            }
            Self::ComputedKey => {
                "A computed key after projects can override project selection or testDir. Replace the computed key with static property names."
            }
            Self::RootComputedKey => {
                "A computed key can override project selection or testDir. Replace the computed key with static property names."
            }
            Self::MutationWrite => {
                "A write can change the exported config. Set the final values in its initializer and remove later writes."
            }
            Self::MutationCall => {
                "A call may mutate the exported config. Keep the config and its project settings out of calls that can change them."
            }
            Self::HelperArguments => {
                "The effect of extra helper arguments is unknown. Keep helper parameters separate and expose the final project settings in a static config."
            }
            Self::Merged => {
                "Later config arguments can override project settings. Combine them into one config object with explicit final values."
            }
        }
    }
}

impl UnresolvedPlaywrightProject {
    pub fn plan_message(&self) -> String {
        if self.cause == UnresolvedPlaywrightCause::StorageState {
            return self.cause.advice().to_owned();
        }
        format!(
            "Cannot determine all Playwright projects. Test selection may be incomplete. {}",
            self.cause.advice()
        )
    }

    pub fn graph_detail(&self) -> String {
        if self.cause == UnresolvedPlaywrightCause::StorageState {
            return self.cause.advice().to_owned();
        }
        if self.cause == UnresolvedPlaywrightCause::List {
            return format!(
                "Cannot determine all Playwright projects. Route and selector dependencies may be missing. {}",
                self.cause.advice()
            );
        }
        format!(
            "Cannot determine all Playwright projects (line {}). Route and selector dependencies may be missing. {}",
            self.line,
            self.cause.advice()
        )
    }
}
