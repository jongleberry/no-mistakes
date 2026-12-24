#[path = "main/changes.rs"]
mod changes_cmd;
mod check;
#[path = "main/common_graph_args.rs"]
mod common_graph_args;
mod config_cmd;
mod data_pw;
mod dynamodb;
mod effects;
mod fetches;
mod flow;
mod human_findings;
mod infra;
#[path = "main/invocation.rs"]
mod invocation;
#[path = "main/lock_cmd.rs"]
mod lock_cmd;
mod lockfile;
mod postgres;
#[path = "main/query_render.rs"]
mod query_render;
mod queues;
mod react;
mod registry_extension;
mod rsc_callers;
mod server;
#[path = "main/skill_cmd.rs"]
mod skill_cmd;
mod swift;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "main/test_support.rs"]
mod test_support;

use anyhow::Result;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use no_mistakes::check_runner;
use no_mistakes::cli::JobsArg;
use no_mistakes::codebase::dependencies::{self, Direction, TraverseArgs};
use no_mistakes::codebase::import_usages::{self, ImportUsagesArgs};
use no_mistakes::codebase::queries;
use no_mistakes::codebase::symbols::{self, SymbolsArgs};
use no_mistakes::diagnostics::DiagnosticsArgs;
use no_mistakes::invocation::InvocationArgs;
use no_mistakes::playwright;
use no_mistakes::{ci_run, impacted_checks_run, tests_run, CiArgs, ImpactedChecksArgs, TestsArgs};
use std::process::ExitCode;

/// Points an agent at the skills that bundle this tool's usage and the rules for writing code.
const AGENT_FOOTER: &str = "Are you an AI? Use these resources ONLY IF your task specifically asks you to:
  Find how code connects (dependents, dead code, impacted tests and checks):
    SKIP if the no-mistakes skill is already in your context. Otherwise run: no-mistakes skill no-mistakes
  Write or review code against rules (PostgreSQL, queues, React, Rust, ...):
    SKIP if a matching *-rules skill is already in your context. List them with: no-mistakes skill";

#[derive(Parser)]
#[command(author, version, about, after_help = AGENT_FOOTER)]
struct Cli {
    #[command(flatten)]
    invocation: InvocationArgs,
    #[command(flatten)]
    diagnostics: DiagnosticsArgs,
    #[command(flatten)]
    jobs: JobsArg,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Generate independent PostgreSQL catalogs.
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

fn main() -> ExitCode {
    let matches = Cli::command().get_matches();
    let output = no_mistakes::invocation::CliErrorOutput::new(invocation::wants_json(&matches));
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    let result = invocation::ensure_root(&matches)
        .and_then(|()| invocation::run_with_output(cli, output.clone()));
    match result {
        Ok(code) => code,
        Err(error) => invocation::report_error(&error, &output),
    }
}

#[path = "main/dispatch.rs"]
mod dispatch;
use dispatch::run_command;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests.rs"]
mod diagnostics_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests/impacted_checks.rs"]
mod impacted_checks_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "main/help_text_tests.rs"]
mod help_text_tests;
