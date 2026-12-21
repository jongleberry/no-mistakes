use serde::{Deserialize, Serialize};

/// Configuration for the `no-mistakes ci` workflow-graph commands.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct CiConfig {
    /// Directories (relative to root) to scan for GitHub Actions workflow YAML.
    /// Defaults to `.github/workflows`.
    pub workflow_dirs: Vec<String>,
    /// Directories (relative to root) holding local action descriptors.
    /// Dependency graphs resolve local `uses:` only beneath these roots.
    pub action_dirs: Vec<String>,
}

impl Default for CiConfig {
    fn default() -> Self {
        Self {
            workflow_dirs: vec![".github/workflows".to_string()],
            action_dirs: Vec::new(),
        }
    }
}

/// Configuration for the `no-mistakes impacted-checks` generic validation commands.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ChecksConfig {
    /// Glob-keyed validation commands (lint, typecheck, etc.).
    pub commands: Vec<CheckCommandDef>,
}

/// A single configured validation command mapped to file globs.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct CheckCommandDef {
    /// Stable identifier used for dedupe and reporting (e.g. `eslint`, `tsc`).
    pub name: String,
    /// File globs (relative to root) that trigger this command.
    pub include: Vec<String>,
    /// File globs (relative to root) that suppress this command.
    pub exclude: Vec<String>,
    /// Repo-relative file paths or globs whose transitive dependencies trigger this command.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entrypoints: Vec<String>,
    /// Opt-in Turbo (`turbo.json`) or Nx (`nx.json` / `project.json`) task input references.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub task_inputs: Vec<TaskInputRef>,
    /// Command tokens, e.g. `["pnpm", "exec", "eslint"]`.
    pub command: Vec<String>,
    /// How matched file paths are added to the command invocation.
    pub file_args: CheckFileArgs,
    /// Run this whole-project command even when no changed files match it.
    pub always: bool,
    /// Other whole-project checks covered by this command when both match.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<String>,
}

impl Default for CheckCommandDef {
    fn default() -> Self {
        Self {
            name: String::new(),
            include: Vec::new(),
            exclude: Vec::new(),
            entrypoints: Vec::new(),
            task_inputs: Vec::new(),
            command: Vec::new(),
            file_args: CheckFileArgs::Append,
            always: false,
            supersedes: Vec::new(),
        }
    }
}

/// Opt-in reference to a Turbo (`turbo.json`) or Nx (`nx.json` / `project.json`) task input definition.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskInputRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turbo: Option<TurboTaskInputRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nx: Option<NxTaskInputRef>,
}

/// Reference to a Turborepo task in `turbo.json` (and optional package `turbo.json`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurboTaskInputRef {
    /// Repo-relative path to root `turbo.json` (defaults to `"turbo.json"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// Task name in `tasks.<task>` (or `<package>#<task>` when `package` is set).
    pub task: String,
    /// Optional workspace package name for `<package>#<task>` lookup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Optional repo-relative project root for project-local inputs and `$TURBO_DEFAULT$`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    /// Optional repo-relative path to a package-level `turbo.json` overriding the root config.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_config: Option<String>,
}

/// Reference to an Nx target in `nx.json` and optional `project.json`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NxTaskInputRef {
    /// Repo-relative path to root `nx.json` (defaults to `"nx.json"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// Optional repo-relative path to `project.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Target name in `project.json` `targets` or `nx.json` `targetDefaults`.
    pub target: String,
    /// Optional repo-relative project root (defaults to `project.json`'s `root`, its parent dir, or `.`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
}

/// How a [`CheckCommandDef`] incorporates the matched changed files.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CheckFileArgs {
    /// Append each matched file to the command as a trailing argument.
    #[default]
    Append,
    /// Run the command once regardless of which files matched (whole-project).
    None,
}
