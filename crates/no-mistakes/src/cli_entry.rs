#[path = "main/changes.rs"]
mod changes_cmd;
#[path = "main/invocation.rs"]
pub mod invocation;
#[path = "main/lock_cmd.rs"]
mod lock_cmd;
#[path = "main/skill_cmd.rs"]
mod skill_cmd;

use crate::check;
use crate::cli::JobsArg;
use crate::codebase::dependencies::{self, Direction, TraverseArgs};
use crate::codebase::import_usages::{self, ImportUsagesArgs};
use crate::codebase::queries;
use crate::codebase::symbols::{self, SymbolsArgs};
use crate::config_cmd;
use crate::data_pw;
use crate::diagnostics::DiagnosticsArgs;
use crate::dynamodb;
use crate::effects;
use crate::fetches;
use crate::flow;
use crate::infra;
use crate::invocation::InvocationArgs;
use crate::lockfile;
use crate::playwright;
use crate::postgres;
use crate::queues;
use crate::react;
use crate::registry_extension;
use crate::rsc_callers;
use crate::server;
use crate::swift;
use crate::{ci_run, impacted_checks_run, tests_run, CiArgs, ImpactedChecksArgs, TestsArgs};
use anyhow::Result;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use std::process::ExitCode;

/// Points an agent at the skills that bundle this tool's usage and the rules for writing code.
const AGENT_FOOTER: &str = "Are you an AI? Use these resources ONLY IF your task specifically asks you to:
  Find how code connects (dependents, dead code, impacted tests and checks):
    SKIP if the no-mistakes skill is already in your context. Otherwise run: no-mistakes skill no-mistakes
  Write or review code against rules (PostgreSQL, queues, React, Rust, ...):
    SKIP if a matching *-rules skill is already in your context. List them with: no-mistakes skill";

#[derive(Parser)]
#[command(
    name = "no-mistakes",
    author,
    version,
    about = "Static analysis tools for codebase dependency and symbol queries",
    after_help = AGENT_FOOTER
)]
pub struct Cli {
    #[command(flatten)]
    pub invocation: InvocationArgs,
    #[command(flatten)]
    pub diagnostics: DiagnosticsArgs,
    #[command(flatten)]
    pub jobs: JobsArg,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
#[expect(
    private_interfaces,
    reason = "cli_entry is doc(hidden) internal glue for the binary tests and N-API runCli"
)]
pub enum Command {
    /// Parse PostgreSQL SQL, generate catalogs, and inventory locks.
    Postgres(postgres::PostgresArgs),
    /// Find files that the given files depend on.
    Dependencies(TraverseArgs),
    /// Find files that depend on the given files.
    Dependents(TraverseArgs),
    /// Find files that depend on the given files (alias for `dependents`).
    Related(TraverseArgs),
    /// List symbols in supported source files or trace the impact of a signature change.
    Symbols(SymbolsArgs),
    /// Report direct import usages in TS/JS files.
    ImportUsages(ImportUsagesArgs),
    /// List the files that directly import a file, plus a dependents count.
    Importers(queries::ImportersArgs),
    /// List a file's named exports and who imports each one.
    ExportsOf(queries::ExportsOfArgs),
    /// Check whether other files reference exports (imports/re-exports count conservatively; non-zero if dead).
    DeadExports(queries::DeadExportsArgs),
    /// List call sites with argument shapes for TS/JS or reference-only rows for native symbols.
    CallSites(queries::CallSitesArgs),
    /// List the static string values in TS/JS files.
    StringLiterals(queries::StringLiteralsArgs),
    /// List the relations named by the SQL templates of TS/JS files.
    SqlRelations(queries::SqlRelationsArgs),
    /// List the static property values passed to named constructors and functions.
    StaticCallProperties(queries::StaticCallPropertiesArgs),
    /// Check whether all imports in a file resolve (non-zero if any do not).
    ResolveCheck(queries::ResolveCheckArgs),
    /// Map Next.js App Router routes to static fetch API calls.
    Fetches(fetches::FetchesArgs),
    /// Show a compact local dependency/symbol flow graph.
    Flow(flow::FlowArgs),
    /// Analyze Playwright route, selector, and fetch coverage.
    Playwright(playwright::PlaywrightArgs),
    /// Analyze React component traits.
    React(react::ReactArgs),
    /// Analyze queue producer/worker relationships (BullMQ, glide-mq).
    Queues(queues::QueuesArgs),
    /// Analyze server route graphs (Express, Hono, Fastify, Koa).
    Server(server::ServerArgs),
    /// Analyze Terraform/OpenTofu resource, module, and output relationships.
    Infra(infra::InfraArgs),
    /// Analyze DynamoDB SDK usage and access patterns.
    Dynamodb(dynamodb::DynamodbArgs),
    /// Analyze Swift package importers and covering test targets.
    Swift(swift::SwiftArgs),
    /// Run configured project checks.
    Check(check::CheckArgs),
    /// Dump the effective resolved configuration.
    Config(config_cmd::ConfigArgs),
    /// Plan, explain, and visualize test impacts based on changed files.
    #[command(alias = "test")]
    Tests(TestsArgs),
    /// Inspect the machine-wide invocation lock.
    Lock(lock_cmd::LockArgs),
    /// Print an agent skill's SKILL.md, or list the skills.
    Skill(skill_cmd::SkillArgs),
    /// Compare categorized changes in local directories.
    Changes(changes_cmd::ChangesArgs),
    /// Analyze lockfile changes (diff packages).
    Lockfile(lockfile::LockfileArgs),
    /// Map changed files to triggered GitHub Actions workflows and env usage.
    Ci(CiArgs),
    /// List the minimal local validation commands for changed files.
    ImpactedChecks(ImpactedChecksArgs),
    /// Find all selector-attribute (e.g. data-pw) usages of a value.
    DataPw(data_pw::DataPwArgs),
    /// Report transitive effect call sites reachable from an entry file.
    Effects(effects::EffectsArgs),
    /// Find server components/pages that transitively import a component (RSC).
    RscCallers(rsc_callers::RscCallersArgs),
    /// Summarize how existing entries register in a registry file.
    RegistryExtension(registry_extension::RegistryExtensionArgs),
}

pub fn run_from_args(args: Vec<String>) -> u8 {
    run_from_args_with_options(args, false)
}

pub fn run_from_args_with_options(args: Vec<String>, own_process: bool) -> u8 {
    let code = no_mistakes_invocation::stack::run_with_analysis_stack(|| {
        no_mistakes_invocation::with_cli_args(&args, || {
            let matches = match Cli::command().try_get_matches_from(&args) {
                Ok(matches) => matches,
                Err(error) => {
                    let _ = error.print();
                    return u8::try_from(error.exit_code()).unwrap_or(1);
                }
            };
            let output = crate::invocation::CliErrorOutput::new(invocation::wants_json(&matches));
            let cli =
                Cli::from_arg_matches(&matches).expect("clap matches parsed from Cli::command()");
            let result = invocation::ensure_root(&matches)
                .and_then(|()| invocation::run_with_options(cli, output.clone(), own_process));
            let code = match result {
                Ok(code) => code,
                Err(error) => invocation::report_error(&error, &output),
            };
            (0u8..=255)
                .find(|&candidate| code == ExitCode::from(candidate))
                .unwrap_or(1)
        })
    });
    let stdout_failed = std::io::Write::flush(&mut std::io::stdout()).is_err();
    let _ = std::io::Write::flush(&mut std::io::stderr());
    if stdout_failed && code == 0 {
        1
    } else {
        code
    }
}

#[path = "main/dispatch.rs"]
mod dispatch;
pub use dispatch::run_command;

#[cfg(test)]
#[path = "cli_entry_tests.rs"]
mod cli_entry_tests;
