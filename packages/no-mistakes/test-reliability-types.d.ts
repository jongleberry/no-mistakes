import type { Unanalyzable } from "./traversal-types";

/** A repository-relative path glob or literal project name with a reason for the exception. */
export type TestReliabilityAllowlistEntry =
  | { path: string; project?: never; reason: string }
  | { project: string; path?: never; reason: string };

/** A repository-relative module and export name treated as Playwright's `test`. */
export interface PlaywrightFixtureExport {
  module: string;
  export: string;
}

/** Options for the `test-no-retries` check rule. */
export interface TestNoRetriesOptions {
  /** Maximum additional attempts, including inherited Bun test.retry defaults. */
  maxRetries?: number;
  allowlist?: TestReliabilityAllowlistEntry[];
  testCommands?: string[][];
  files?: string[];
  fixtures?: PlaywrightFixtureExport[];
  /** What to do with a part of a runner config that cannot be read; default: `"report"`. */
  unanalyzable?: Unanalyzable;
}

/** Options for the `playwright-no-serial` check rule. */
export interface PlaywrightNoSerialOptions {
  unanalyzable?: Unanalyzable;
  allowlist?: TestReliabilityAllowlistEntry[];
  fixtures?: PlaywrightFixtureExport[];
}
