/**
 * Literal per-package or per-Xcode-container Swift runner argv from `tests.swift.baseCommands`.
 * Keys are declared `tests.swift.packages`, `tests.swift.xcode.projects[].path`, or
 * `tests.swift.xcode.workspaces[].path` paths. Omitted SwiftPM packages use `["swift", "test"]`
 * and omitted Xcode containers use `["xcodebuild", "test"]`.
 */
export interface SwiftPackageBaseCommands {
  [packageRoot: string]: string[];
}

/**
 * One declared `.xcodeproj` or `.xcworkspace` container under `tests.swift.xcode`.
 */
export interface XcodeContainerConfig {
  /** Path to `.xcodeproj` or `.xcworkspace`, relative to the repository root. */
  path: string;
  /** Optional Xcode scheme name for `xcodebuild test -scheme <scheme>`. */
  scheme?: string;
  /** Optional test plan name or `.xctestplan` path for `xcodebuild test -testPlan <name>`. */
  testPlan?: string;
}

/**
 * Explicit opt-in Xcode project, workspace, and test plan configuration under `tests.swift.xcode`.
 */
export interface XcodeConfig {
  /** Explicit `.xcodeproj` containers relative to the repository root. */
  projects?: XcodeContainerConfig[];
  /** Explicit `.xcworkspace` containers relative to the repository root. */
  workspaces?: XcodeContainerConfig[];
  /** Explicit `.xctestplan` files relative to the repository root. */
  testPlans?: string[];
}
