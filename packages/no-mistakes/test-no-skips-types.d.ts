import type { Unanalyzable } from "./traversal-types";

/** Kinds of skip/disable directives that `test-no-skips` can explicitly allow. */
export type TestNoSkipsAllowKind = "ignore" | "skip" | "conditional" | "disabled";

/** Options for native `test-no-skips` check applications. */
export interface TestNoSkipsOptions {
  /** Additional qualified Python unittest bases. Defaults to an empty list. */
  pythonTestBases?: string[];
  /** Skip kinds permitted without reporting a finding. Default: `[]`. */
  allow?: TestNoSkipsAllowKind[];
  /** How a Swift class whose XCTest base cannot be traced is reported; default: `"advise"`. */
  unanalyzable?: Unanalyzable;
}

/** Options for `test-no-duplicate-bodies` check applications. */
export interface TestNoDuplicateBodiesOptions {
  /** Additional qualified Python unittest bases. Defaults to an empty list. */
  pythonTestBases?: string[];
  unanalyzable?: Unanalyzable;
}
