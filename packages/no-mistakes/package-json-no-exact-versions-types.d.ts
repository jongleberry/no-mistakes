import type { Effort, Unanalyzable } from "./traversal-types";

export interface PackageJsonNoExactVersionsAllowedManifest {
  /** Repository-relative path to the package.json whose named dependencies may stay exact. */
  manifest: string;
  /** Exact package names allowed in this manifest's dependency fields. */
  packages: string[];
}

export interface PackageJsonNoExactVersionsOptions {
  /** Per-manifest package names exempt from the exact-version report. */
  allowedPackages?: PackageJsonNoExactVersionsAllowedManifest[];
  /** Repository-relative globs excluded from scanning, such as test fixture workspaces. */
  excludePaths?: string[];
  /** Requested analysis effort. This rule runs at max either way. */
  effort?: Effort;
  /** Policy for missing, unreadable, or malformed package.json input, defaulting to report. */
  unanalyzable?: Unanalyzable;
}
