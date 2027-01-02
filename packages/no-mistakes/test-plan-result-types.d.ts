import type { ImpactReason } from "./test-impact-types";
import type { TestPlanFramework } from "./test-types";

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
  /** Working directory relative to the repository root. Vitest config and file arguments are relative to it. */
  cwd?: string;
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
  /** Working directory relative to the repository root. Vitest config and file arguments are relative to it. */
  cwd?: string;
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
   * `vitest-suite-unresolved` identifies partially readable typecheck or benchmark
   * patterns in test impact. Ordinary Vitest project selection is unaffected.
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
   * `omitted-server-route` means a handler's public path could not be resolved.
   * When candidate handlers are known, the plan follows possible client links.
   * `ruby-mixin-unresolved` identifies the first computed Rails `include` or
   * `prepend` argument per file. The warning does not widen the plan, so tests
   * that rely on constants from the unknown module can be missed.
   * `unplaced-rust-name` means a changed Rust file may declare a name that
   * another crate uses in a way that leads to no file. The plan follows it.
   * `unreadable-markdown` names a Markdown page whose links are unknown. The
   * tests that depend on the page are selected, because it could link to a
   * changed file.
   * `angular-config-unreadable` names an Angular `angular.json` or `project.json`
   * manifest that could not be read or parsed; no replacement edge is added there.
   * `angular-build-unresolved` names a changed replacement file whose Angular
   * unit-test build could not be resolved; every replacement array of that build
   * target stays possible.
   * For `test-plan-group-truncated`, file identifies the capped group (e.g. `vitest.groups[0]`).
   * `unconfigured-test-runner` means a named framework plan stayed empty while
   * the requested runner is not configured, another runner is, and planner
   * discovery finds no tests that runner could plan for any change. Its `file`
   * names the missing `tests.<runner>` setting (`tests.rust` for Cargo) and
   * its message names the requested and configured runners.
   * `go-module-not-in-go-work` names a Go module whose test command fails,
   * because the root `go.work` (its `file`) does not list the module.
   * `go-work-unreadable` gives the error for a root `go.work` that is invalid.
   * `unknown-changed-file` names a changed file that is neither on disk nor
   * known to Git: an earlier commit deleted it, or the path is misspelled.
   * `untraced-deleted-file` names a deleted native source, helper, manifest,
   * lockfile or fixture whose test users could not be determined.
   * `empty-queue-glob` names a `projects.<name>.queues` glob that selects no file.
   * `playwright-project-missing` is an advisory warning for a selected explicit
   * `tests.playwright.projects.<name>` policy that is provably absent from the
   * target's statically read Playwright runner config — or, when the target
   * names no loaded config, from every statically read Playwright runner config
   * (including a fully read config with no `projects` key). The command is kept
   * unchanged, fallback is not triggered, and coverage is not marked incomplete.
   * `cargo-bench-skipped` names a changed or deleted Rust file that belongs only
   * to a benchmark target (`[[bench]]` or Cargo-discovered `benches/` without
   * `test = true`), so no Cargo test or nextest command is selected for it.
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
