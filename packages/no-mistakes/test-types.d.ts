import type { ImpactReason } from "./test-impact-types";
import type { SymbolEntrypoint } from "./traversal-types";

/** A named project under `.no-mistakes.yml` `tests.vitest.projects`. */
export interface VitestProjectPolicy {
  include?: string[];
  exclude?: string[];
  /** Repository-root-relative setup modules for this project's matched tests. */
  setup_files?: string[];
  integration_suites?: Record<string, string[]>;
}

/** Runner binary configured under `tests.rust.runner` in `.no-mistakes.yml`. */
export type CargoTestRunner = "nextest" | "cargo-test";

/** Runner accepted by `testsPlan`, `testsTargets`, and `TestExecutionTarget`. */
export type TestPlanFramework =
  | "vitest"
  | "playwright"
  | "dotnet"
  | "swift"
  | "python"
  | "go"
  | "cargo"
  | "rails"
  | "php"
  | "java"
  | "kotlin"
  | "elixir"
  | "dart"
  | "bun"
  | "node"
  | "jest";

/** Git comparison input. A head revision is meaningful only with a base. */
export type GitDiffRevisions = { base?: string; head?: never } | { base: string; head: string };

/** How test planning handles a fallback caused by an unresolved runner config. */
export type UnresolvedTestConfig = "warn" | "error";

/** Shared option bag for `testsPlan()`. Direct-owner plans omit incompatible fields via `TestsPlanOptions`. */
export interface TestsPlanOptionsBase {
  framework?: TestPlanFramework;
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  /** Baseline for dependency changes. pnpm retains the carrier for unmatched peers or a suffix edit contradicted by a fixed snapshot pin. */
  base?: string;
  /** Head revision. Requires `base`. */
  head?: string;
  /** Git diff refspec, e.g. "origin/main...HEAD". Sugar for base/head. */
  fromGitDiff?: string;
  changedFiles?: string[];
  changedFilesFile?: string;
  /** Path to a schemaVersion 1 changes diff report. Invalid or incomplete reports select the full suite. */
  changes?: string;
  /** Inline unified diff. Configured JSON assets can use hunks for key-level selection. */
  diff?: string;
  /** Entrypoints to trace impact from: strings may use file#export, or pass { file, symbol }. */
  entrypoints?: Array<string | SymbolEntrypoint>;
  /**
   * Enables symbol fields in entrypoints and symbol-node traversal.
   * JSON asset keys can narrow traced module-level reader exports.
   */
  includeSymbols?: boolean;
  /** Playwright run-all plans reject effective testDir accessors and unresolved dynamic directories. */
  environment?: string;
  limitPercent?: number;
  limitFiles?: number;
  /** Override testPlan.unresolvedConfig, which defaults to "warn". */
  unresolvedConfig?: UnresolvedTestConfig;
  globalConfigFallback?: boolean;
  /** Include the markdown PR comment as `comment` on the returned plan. */
  includeComment?: boolean;
  /** Keep only selected tests whose relative path matches one of these globs. */
  includeGlob?: string[];
}

/**
 * Options for `testsPlan()`. Direct-owner plans intentionally bypass normal
 * test-plan policy, so their incompatible options are rejected at compile time.
 */
export type TestsPlanOptions = GitDiffRevisions &
  (
    | (Omit<
        TestsPlanOptionsBase,
        | "framework"
        | "limitPercent"
        | "limitFiles"
        | "globalConfigFallback"
        | "unresolvedConfig"
        | "changes"
      > & {
        /** Select changed framework-owned tests plus tests one reverse graph edge away. */
        directTestOwner: true;
        framework: TestPlanFramework;
        /** Direct-owner selection is bounded to changed files; use testsImpact for explicit entrypoints. */
        entrypoints?: never;
        limitPercent?: never;
        limitFiles?: never;
        globalConfigFallback?: never;
        unresolvedConfig?: never;
        changes?: never;
      })
    | (TestsPlanOptionsBase & { directTestOwner?: false })
  );

export interface TestsImpactOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  /** Entrypoints to trace impact from: strings may use file#export, or pass { file, symbol }. */
  entrypoints: Array<string | SymbolEntrypoint>;
  /** Enables symbol fields in entrypoints and symbol-node traversal. */
  includeSymbols?: boolean;
}

export interface TestsTargetsOptions {
  framework: TestPlanFramework;
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  files: string[];
}

/**
 * Why dependency coverage in a plan is unfinished.
 * `fallbackTriggered` is not a substitute for this marker.
 */
export type TestPlanIncompletenessKind = "dependency-baseline-missing";

export interface TestPlanIncompleteness {
  kind: TestPlanIncompletenessKind;
  /** Root-relative manifests or lockfiles that had no comparison baseline. */
  files: string[];
}

export type TestPlanInventoryScope = "repository" | "projects";

export interface TestPlanInventorySources {
  repository: number;
  projects: number;
  runnerTests: number;
  runnerSetups: number;
  frameworkScope: number;
  imports: number;
  explicitInputs: number;
}

export interface TestPlanInventoryProject {
  name: string;
  files: number;
}

export interface TestPlanInventory {
  scope: TestPlanInventoryScope;
  totalFiles: number;
  skippedFiles: number;
  sources: TestPlanInventorySources;
  projects?: TestPlanInventoryProject[];
}

export interface TestPlan {
  /** Complete deterministic changed-file inventory, relative to the request root. */
  changedFiles: string[];
  /** Paths absent from selected tests and their reasons before optional fallback. Omitted when empty. */
  unaccountedChangedFiles?: string[];
  /** Vitest follows named barrel exports and tracks eager initialization through runtime imports. */
  selectedTests: SelectedTest[];
  groups?: TestPlanGroup[];
  warnings: TestPlanWarning[];
  fallbackTriggered: boolean;
  fallbackReason?: string | null;
  /**
   * Present when dependency coverage is unfinished. A scoped fallback can
   * still set `fallbackTriggered` without covering these files.
   */
  incomplete?: TestPlanIncompleteness[];
  executionTargets?: GroupedExecutionTarget[];
  comment?: string | null;
  inventory?: TestPlanInventory;
}

export interface GroupedExecutionTarget {
  runner: TestPlanFramework;
  config?: string | null;
  project?: string | null;
  /** Path-prefix display name, such as a Swift package root. */
  name?: string;
  baseCommand: string[];
  runnerArgs: string[];
  testFiles: string[];
}

/** Files in a native test target with no recognized test declaration. */
export type SelectedTestKind = "support";

export interface SelectedTest {
  testFile: string;
  /** Labels Swift or .NET helpers without removing their reasons or targets. */
  kind?: SelectedTestKind;
  /** True when a native plan retains the whole target or project. */
  fullSuite?: boolean;
  fullSuiteReason?: string;
  confidence: "low" | "medium" | "high";
  reasons: ImpactReason[];
  targets?: TestExecutionTarget[];
}

export interface TestExecutionTarget {
  runner: TestPlanFramework;
  config?: string | null;
  /** True when config is a Vitest workspace/project-array source rendered with --workspace. */
  workspace?: boolean;
  project?: string | null;
  /** Path-prefix display name, such as a Swift package root. */
  name?: string;
  /** Swift uses {@link SwiftPackageBaseCommands} or `["swift", "test"]`. Xcode containers ({@link XcodeConfig}) use `["xcodebuild", "test"]` by default. Cargo uses {@link CargoTestRunner} (`["cargo", "nextest", "run"]` or `["cargo", "test"]`). */
  baseCommand: string[];
  runnerArgs: string[];
}

export interface TestPlanGroup {
  type: string;
  selected: string[];
  remaining: number;
  /** Present when a group or plan limit excluded eligible tests. */
  truncated?: true;
  /** Tests picked at the limit, before any later narrowing. */
  selectedCount?: number;
  /** Eligible tests in this group before applying its limit. */
  candidateCount?: number;
  limit?: number | null;
}

export interface TestPlanWarning {
  /**
   * `test-config-fallback` can indicate incomplete Playwright or Vitest project
   * selection, including when a factory declaration may mutate the returned
   * project list, uses destructuring or lacks an initializer,
   * or no known test matches.
   * `dotnet-msbuild-fallback` identifies a project evaluated statically after
   * MSBuild failed, or a configured .NET project that is missing, unreadable or
   * invalid. Without the SDK, a malformed imported MSBuild file (such as
   * `Directory.Build.props`) is reported once under its own `file` with the
   * configured projects it affects, and an unavailable SDK uses file `.` and
   * lists the valid projects evaluated statically.
   * `unreadable-source` names a source or manifest that could not be read, so
   * a test connected through it can be missing.
   * `unreadable-launch-folder` means a changed file could be the one a process
   * launch names under a folder that cannot be read. The plan selects the tests
   * behind that launch by a guessed link, with `unreadable-launch` in `via`.
   * `unplaced-rust-name` means a changed Rust file may declare a name that
   * another crate uses in a way that leads to no file. The plan follows it.
   * `unreadable-markdown` names a Markdown page whose links are unknown. The
   * tests that depend on the page are selected, because it could link to a
   * changed file.
   * For `test-plan-group-truncated`, file identifies the capped group (e.g. `vitest.groups[0]`).
   * `go-module-not-in-go-work` names a Go module whose test command fails,
   * because the root `go.work` (its `file`) does not list the module.
   * `go-work-unreadable` gives the error for a root `go.work` that is invalid.
   * `unknown-changed-file` names a changed file that is neither on disk nor
   * known to Git: an earlier commit deleted it, or the path is misspelled.
   * `empty-queue-glob` names a `projects.<name>.queues` glob that selects no file.
   * Includes `cargo-target-unresolved` for ambiguous Rust targets and
   * `json-asset-key-fallback` when a configured JSON asset uses the same
   * whole-file selection as the policy-disabled plan, including ambiguous
   * nested object IDs and potentially exposed catalog readers. A require
   * parameter passed String can still load a reader through a replaced global
   * with a quoted path or a template literal without substitutions, even
   * if the file has no other import of that module. A shared helper can
   * receive a loader that resolves paths from the calling test or from
   * the module defining an imported callback, including through re-exports.
   * CommonJS callbacks keep their defining file through static require forwarding.
   * Node default imports use the final module.exports value, including writes
   * through aliases of that object. Nested callbacks retain their group origin.
   */
  type: string;
  message: string;
  file: string;
  line?: number;
}

export interface TestsTargetsReport {
  framework: TestPlanFramework;
  tests: TestTargetRow[];
  /**
   * Non-fatal target resolution diagnostics. For `dotnet`, projects or imported
   * MSBuild files that failed to load appear as `dotnet-msbuild-fallback` when
   * every requested file is owned by a loaded project; if any requested file has
   * no owner while a configured .NET project failed to load, `testsTargets()` rejects.
   */
  warnings: TestTargetWarning[];
}

export interface TestTargetRow {
  testFile: string;
  targets: TestExecutionTarget[];
}

export interface TestTargetWarning {
  /** Includes `cargo-target-unresolved` (which retains an empty `targets` array) and `dotnet-msbuild-fallback`. */
  type: string;
  message: string;
  file: string;
}

export * from "./lockfile-diff-types";
export * from "./test-plan-document-types";
export * from "./test-impact-types";
