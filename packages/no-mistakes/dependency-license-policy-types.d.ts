import type { Unanalyzable } from "./traversal-types";

export interface DependencyLicenseException {
  /** License identifier or SPDX expression covered by this exception. */
  license: string;
  /** Optional exact package names; omit to allow the license globally. */
  packages?: string[];
  /** Non-empty justification for allowing this license. */
  reason: string;
}

export type DependencyLicenseInputFormat = "pnpm" | "npm-query" | "yarn-table" | "cyclonedx";

export interface DependencyLicensePolicyOptions {
  /** Path to the local dependency license report file. */
  inputPath: string;
  /** Report format adapter for `inputPath`, defaulting to `"pnpm"`. */
  inputFormat?: DependencyLicenseInputFormat;
  /** Exact license IDs to deny (for example `UNLICENSED`, `Unknown`, or `""`). */
  deniedLicenseIds?: string[];
  /** SPDX license ID prefixes to deny (for example `GPL`, `AGPL`, `LGPL`, `MPL`). */
  deniedLicensePrefixes?: string[];
  /** Map of non-SPDX license strings to SPDX expressions or license IDs. */
  licenseAliases?: Record<string, string>;
  /** Reasoned global or package-scoped exceptions. */
  exceptions?: DependencyLicenseException[];
  /** Require exceptions to include + and WITH modifiers, defaulting to false. */
  exactExceptionRequirements?: boolean;
  /** Parse deprecated SPDX IDs and legacy GNU + forms, defaulting to false. */
  allowDeprecatedLicenseIds?: boolean;
  /** Reject custom SPDX license and addition references in any branch, defaulting to false. */
  rejectCustomLicenseReferences?: boolean;
  /** Report configured exceptions that match no package in the input, defaulting to true. */
  reportStaleExceptions?: boolean;
  /** Policy for missing, unreadable, or malformed JSON input, defaulting to report. */
  unanalyzable?: Unanalyzable;
}
