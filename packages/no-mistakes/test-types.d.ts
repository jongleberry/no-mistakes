import type { SymbolEntrypoint } from "./traversal-types";

/** A named project under `.no-mistakes.yml` `tests.vitest.projects`. */
export interface VitestProjectPolicy {
  include?: string[];
  exclude?: string[];
  /** Repository-root-relative setup modules for this project's matched tests. */
  setup_files?: string[];
  integration_suites?: Record<string, string[]>;
}

/** Explicit runner for tests.python in the repository configuration. */
export type PythonTestRunner = "pytest" | "unittest" | "django";

/** Configuration read by testsPlan and testsTargets from the same config file. */
export type PythonTestConfig = { packages?: string[] } & (
  | { runner: "django"; settingsModule: string }
  | { runner?: Exclude<PythonTestRunner, "django">; settingsModule?: string }
);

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

/** Whole percentage, absolute test file count, or opt out of compact plans. */
export type FullSuiteThreshold = `${number}%` | number | "off";
/** Return all files in planner warnings. Defaults to a five-file preview. */
export type FullWarningFiles = boolean;
export type ReportSizeLimit = number | "off";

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
  /** Patch path relative to the Node process. Choose only one diff source. */
  diffFile?: string;
  /** Read a unified diff from standard input. */
  diffStdin?: boolean;
  /** Run a command in the project root and read its stdout as a unified diff. */
  diffCommand?: string;
  /** Entrypoints to trace impact from: strings may use file#export, or pass { file, symbol }. */
  entrypoints?: Array<string | SymbolEntrypoint>;
  /**
   * Enables symbol fields in entrypoints and symbol-node traversal.
   * JSON asset keys can narrow traced module-level reader exports.
   */
  includeSymbols?: boolean;
  /** Playwright run-all plans reject effective testDir accessors and unresolved dynamic directories. */
  environment?: string;
  /** Recommend the full suite above this threshold. Defaults to 50% of scoped test files. "off" disables only the file threshold; reportSizeLimit still applies. */
  fullSuiteThreshold?: FullSuiteThreshold;
  fullWarningFiles?: FullWarningFiles;
  /** Maximum UTF-16 units of native plan JSON, as a finite nonnegative integer or "off". Defaults to 536870888. */
  reportSizeLimit?: ReportSizeLimit;
  limitPercent?: number;
  limitFiles?: number;
  /** Override testPlan.unresolvedConfig, which defaults to "warn". */
  unresolvedConfig?: UnresolvedTestConfig;
  globalConfigFallback?: boolean;
  /** Include the markdown PR comment as `comment` on the returned plan. */
  includeComment?: boolean;
  /** Keep only selected tests whose relative path matches one of these globs. */
  includeGlob?: string[];
  /** Angular configuration(s), comma separated, that `ng test` runs with. Defaults to each unit-test target's `defaultConfiguration`. */
  configuration?: string;
  /** Output JSON shape. Defaults to `"json"`. */
  format?: "json";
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
  /** Output JSON shape. Defaults to `"json"`. */
  format?: "json";
}

export type * from "./test-plan-result-types";
export type * from "./lockfile-diff-types";
export type * from "./test-plan-document-types";
export type * from "./test-impact-types";
