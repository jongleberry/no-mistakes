import type { TestPlanWarning } from "./test-plan-result-types";
import type { FullWarningFiles, GitDiffRevisions } from "./test-types";

// Types for the `ci` and `impacted-checks` commands. Option interfaces use
// camelCase (deserialized with rename_all = "camelCase"); report interfaces use
// snake_case to match the serde-serialized output.

export interface CiImpactOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Changed file paths (relative to root or absolute). */
  files: string[];
}

export interface CiEnvOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Environment variable name (case-sensitive). */
  var: string;
}

export type ImpactedChecksOptions = GitDiffRevisions & {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  changedFiles?: string[];
  changedFilesFile?: string;
  /** Inline unified diff. Use at most one of diff, diffFile, diffStdin, and diffCommand. */
  diff?: string;
  /** Unified diff file path, relative to the Node process's current working directory. */
  diffFile?: string;
  /** Read a unified diff from stdin. */
  diffStdin?: boolean;
  /** Shell command whose stdout is a unified diff. */
  diffCommand?: string;
  /** Test plan environment name from config (defaults to "pre-push"). */
  environment?: string;
  /** Return configured generic commands only; skip test-framework discovery and selection. */
  genericOnly?: boolean;
  fullWarningFiles?: FullWarningFiles;
  /** Skip `always: true` entries from `checks.commands`. */
  skipAlways?: boolean;
  /** Angular configuration(s), comma separated, that `ng test` runs with. Defaults to each unit-test target's `defaultConfiguration`. */
  configuration?: string;
  /** Include ordered analysis phase timings in the returned report. */
  timings?: boolean;
};

export type TriggerMatch = "matched" | "always" | "not-matched" | "no-path-events";
export type PermissionLevel = "read" | "write" | "none";
export type PermissionSource = "job" | "workflow" | "default";

export interface ResolvedPermissions {
  source: PermissionSource;
  scopes: Record<string, PermissionLevel>;
  assumed_default: boolean;
}

export interface CiWarning {
  /** Workflow file, or a changed file that is neither on disk nor known to Git. */
  path: string;
  message: string;
}

export interface MatchedFilter {
  event: string;
  pattern: string;
}

export interface ImpactedJob {
  id: string;
  name?: string;
  uses?: string;
  permissions: ResolvedPermissions;
}

export interface ImpactedWorkflow {
  path: string;
  name?: string;
  trigger: TriggerMatch;
  reusable: boolean;
  matched_filters: MatchedFilter[];
  jobs: ImpactedJob[];
}

export interface CiImpactReport {
  changed_files: string[];
  workflows: ImpactedWorkflow[];
  warnings: CiWarning[];
}

export type EnvLocationKind = "definition" | "reference";
export type EnvScope = "workflow" | "job" | "step";

export interface CiEnvLocation {
  kind: EnvLocationKind;
  scope: EnvScope;
  job?: string;
  value?: string;
}

export interface CiEnvFile {
  path: string;
  locations: CiEnvLocation[];
}

export interface CiEnvReport {
  variable: string;
  files: CiEnvFile[];
  warnings: CiWarning[];
}

export type CheckKind = "test" | "generic";

export interface CheckCommand {
  name: string;
  kind: CheckKind;
  /** Run command from this repository-relative directory. Defaults to the root. */
  cwd?: string;
  command: string[];
  files?: string[];
}

export interface ImpactedChecksTiming {
  phase: string;
  duration_ms: number;
}

export interface ImpactedChecksEmptyResult {
  code: "no-changed-files" | "no-impacted-checks";
  message: string;
}

/** A bundled rules skill that covers part of an impacted-checks report. */
export interface ImpactedChecksSkill {
  /** Skill name; `no-mistakes skill <name>` prints its text. */
  name: string;
  /**
   * Report files the skill covers, sorted: changed files for a path signal, selected test files
   * for a test-framework signal. Omitted when the signal names no file.
   */
  files?: string[];
}

export interface ImpactedChecksReport {
  changed_files: string[];
  checks: CheckCommand[];
  warnings: TestPlanWarning[];
  fallback_triggered: boolean;
  /** Present only when no changed files or impacted checks were found. */
  empty_result?: ImpactedChecksEmptyResult;
  /** Rules skills covering what changed, sorted by name. Omitted when none applies. */
  skills?: ImpactedChecksSkill[];
  /** Present only when `timings: true` was requested. */
  timings?: ImpactedChecksTiming[];
}
